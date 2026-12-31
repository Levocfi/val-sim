use std::collections::HashSet;

#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use valsim_domain::{AgentLoadoutSelection, OfficialDataset, Role, TeamRoster, TelemetryBucketKey};
use valsim_sim::{
    CompiledEngine, CompiledTeam, MatchupConfig, detect_team_profile, simulate_matchup,
};

use crate::error::AnalyticsError;
use crate::matchup::{lookup_counter_reason, lookup_synergy_reason};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapAdvisorRequest {
    pub team_a: TeamRoster,
    pub team_b: TeamRoster,
    pub map_id: String,
    pub bucket: TelemetryBucketKey,
    pub locked_slots: [bool; 5],
    pub banned_agents: Vec<String>,
    pub auto_ban_top_4: bool,
    pub trials: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounterSwapRecommendation {
    pub slot: usize,
    pub role: Role,
    pub from_agent_id: String,
    pub from_agent_name: String,
    pub to_agent_id: String,
    pub to_agent_name: String,
    pub projected_win_rate: f32,
    pub delta_win_rate: f32,
    pub live_win_rate: f32,
    pub live_pick_rate: f32,
    pub live_ban_rate: f32,
    pub ban_warning: Option<String>,
    pub primary_reason: String,
    pub secondary_reason: String,
    pub default_loadout: AgentLoadoutSelection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompCandidateResult {
    pub roster: TeamRoster,
    pub win_rate_a: f32,
    pub delta_vs_current: f32,
    pub archetype_label: String,
    pub highlights: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FullCompOptimizationResult {
    pub baseline_win_rate: f32,
    pub effective_bans: Vec<String>,
    pub best_counter: CompCandidateResult,
    pub worst_trap: CompCandidateResult,
}

/// Evaluates every legal single-agent replacement across unlocked slots using CRN-paired MR12 trials.
pub fn recommend_counter_swaps(
    dataset: &OfficialDataset,
    engine: &CompiledEngine,
    req: &SwapAdvisorRequest,
) -> Result<Vec<CounterSwapRecommendation>, AnalyticsError> {
    let team_a = engine.compile_team(&req.team_a)?;
    let team_b = engine.compile_team(&req.team_b)?;
    let map_idx = engine.map_idx(&req.map_id)?;
    let bucket =
        TelemetryBucketKey::normalized(req.bucket.queue, req.bucket.region, req.bucket.tier);
    let crn_seed = 0x0003_0003_5641_4c53_u64;
    let eval_trials = req.trials.clamp(5_000, 40_000);

    let baseline = simulate_matchup(
        engine,
        team_a,
        team_b,
        MatchupConfig {
            map_idx,
            bucket,
            trials: eval_trials,
            base_seed: crn_seed,
        },
    )?;

    let bans = effective_ban_set(dataset, bucket, &req.banned_agents, req.auto_ban_top_4);
    let rates = dataset.telemetry_for(bucket);

    // Valorant allows flexible role compositions across all 5 slots while preventing duplicate agents.
    let mut candidates = Vec::new();
    for slot in 0..5usize {
        if req.locked_slots[slot] {
            continue;
        }
        let current_idx = team_a.agents[slot];
        for (cand_idx, cand_agent) in dataset.agents.iter().enumerate() {
            if cand_idx == current_idx || bans.contains(&cand_agent.id) {
                continue;
            }
            if team_a.agents.contains(&cand_idx) {
                continue;
            }
            candidates.push((slot, cand_agent.role, current_idx, cand_idx));
        }
    }

    let eval_cand = |(slot, role, from_idx, to_idx): (usize, Role, usize, usize)| {
        let mut next_team = team_a;
        let to_agent = &dataset.agents[to_idx];
        let default_loadout = to_agent.default_meta_loadout();
        next_team.agents[slot] = to_idx;
        next_team.loadouts[slot] = default_loadout;

        let sim = simulate_matchup(
            engine,
            next_team,
            team_b,
            MatchupConfig {
                map_idx,
                bucket,
                trials: eval_trials,
                base_seed: crn_seed,
            },
        )
        .ok()?;

        let from_agent = &dataset.agents[from_idx];
        let rate = rates.and_then(|t| t.entries.get(&to_agent.id)).copied();
        let live_win_rate = rate.map(|r| r.winrate).unwrap_or(50.0);
        let live_pick_rate = rate.map(|r| r.pickrate).unwrap_or(0.0);
        let live_ban_rate = rate.map(|r| r.banrate).unwrap_or(0.0);
        let ban_warning = if live_ban_rate >= 15.0 {
            Some(format!("High contest/ban rate ({live_ban_rate:.1}%)"))
        } else {
            None
        };
        let (primary_reason, secondary_reason) =
            build_swap_reasons(dataset, engine, to_idx, next_team, team_b, slot);

        Some(CounterSwapRecommendation {
            slot,
            role,
            from_agent_id: from_agent.id.clone(),
            from_agent_name: from_agent.name.clone(),
            to_agent_id: to_agent.id.clone(),
            to_agent_name: to_agent.name.clone(),
            projected_win_rate: sim.win_rate_a,
            delta_win_rate: sim.win_rate_a - baseline.win_rate_a,
            live_win_rate,
            live_pick_rate,
            live_ban_rate,
            ban_warning,
            primary_reason,
            secondary_reason,
            default_loadout,
        })
    };

    #[cfg(feature = "parallel")]
    let mut recommendations: Vec<CounterSwapRecommendation> =
        candidates.into_par_iter().filter_map(eval_cand).collect();
    #[cfg(not(feature = "parallel"))]
    let mut recommendations: Vec<CounterSwapRecommendation> =
        candidates.into_iter().filter_map(eval_cand).collect();

    recommendations.sort_by(|a, b| b.delta_win_rate.total_cmp(&a.delta_win_rate));
    recommendations.truncate(20);
    Ok(recommendations)
}

/// Runs multi-slot coordinate-ascent MR12 search to find Best Counter and Worst Trap comps.
pub fn optimize_full_comp(
    dataset: &OfficialDataset,
    engine: &CompiledEngine,
    req: &SwapAdvisorRequest,
) -> Result<FullCompOptimizationResult, AnalyticsError> {
    let team_a = engine.compile_team(&req.team_a)?;
    let team_b = engine.compile_team(&req.team_b)?;
    let map_idx = engine.map_idx(&req.map_id)?;
    let bucket =
        TelemetryBucketKey::normalized(req.bucket.queue, req.bucket.region, req.bucket.tier);
    let bans = effective_ban_set(dataset, bucket, &req.banned_agents, req.auto_ban_top_4);
    let seed = 0x0004_0004_5641_4c53_u64;
    let search_trials = (req.trials / 5).clamp(3_000, 12_000);
    let final_trials = req.trials.clamp(12_000, 60_000);

    let baseline = simulate_matchup(
        engine,
        team_a,
        team_b,
        MatchupConfig {
            map_idx,
            bucket,
            trials: final_trials,
            base_seed: seed,
        },
    )?;

    let best_team = coordinate_search(
        dataset,
        engine,
        team_a,
        team_b,
        map_idx,
        bucket,
        &req.locked_slots,
        &bans,
        search_trials,
        seed,
        true,
    )?;

    let worst_team = coordinate_search(
        dataset,
        engine,
        team_a,
        team_b,
        map_idx,
        bucket,
        &req.locked_slots,
        &bans,
        search_trials,
        seed ^ 0xfeed_face,
        false,
    )?;

    let best_sim = simulate_matchup(
        engine,
        best_team,
        team_b,
        MatchupConfig {
            map_idx,
            bucket,
            trials: final_trials,
            base_seed: seed,
        },
    )?;
    let worst_sim = simulate_matchup(
        engine,
        worst_team,
        team_b,
        MatchupConfig {
            map_idx,
            bucket,
            trials: final_trials,
            base_seed: seed,
        },
    )?;

    let mut effective_bans: Vec<String> = bans.into_iter().collect();
    effective_bans.sort();

    Ok(FullCompOptimizationResult {
        baseline_win_rate: baseline.win_rate_a,
        effective_bans,
        best_counter: build_comp_candidate(
            dataset,
            engine,
            best_team,
            team_b,
            bucket,
            best_sim.win_rate_a,
            baseline.win_rate_a,
            true,
        ),
        worst_trap: build_comp_candidate(
            dataset,
            engine,
            worst_team,
            team_b,
            bucket,
            worst_sim.win_rate_a,
            baseline.win_rate_a,
            false,
        ),
    })
}

#[allow(clippy::too_many_arguments)]
fn coordinate_search(
    dataset: &OfficialDataset,
    engine: &CompiledEngine,
    start: CompiledTeam,
    enemy: CompiledTeam,
    map_idx: usize,
    bucket: TelemetryBucketKey,
    locked: &[bool; 5],
    bans: &HashSet<String>,
    trials: u32,
    seed: u64,
    maximize: bool,
) -> Result<CompiledTeam, AnalyticsError> {
    let mut current = start;
    for _pass in 0..2usize {
        let mut improved = false;
        for slot in 0..5usize {
            if locked[slot] {
                continue;
            }
            let pool: Vec<usize> = dataset
                .agents
                .iter()
                .enumerate()
                .filter(|(idx, a)| {
                    if bans.contains(&a.id) && *idx != current.agents[slot] {
                        return false;
                    }
                    !current
                        .agents
                        .iter()
                        .enumerate()
                        .any(|(s, &other)| s != slot && other == *idx)
                })
                .map(|(idx, _)| idx)
                .collect();

            if pool.is_empty() {
                return Err(AnalyticsError::NoEligibleAgents);
            }

            let eval_slot = |cand_idx: usize| {
                let mut candidate = current;
                candidate.agents[slot] = cand_idx;
                candidate.loadouts[slot] = dataset.agents[cand_idx].default_meta_loadout();
                let sim = simulate_matchup(
                    engine,
                    candidate,
                    enemy,
                    MatchupConfig {
                        map_idx,
                        bucket,
                        trials,
                        base_seed: seed,
                    },
                )
                .ok()?;
                Some((cand_idx, sim.win_rate_a))
            };

            #[cfg(feature = "parallel")]
            let scored: Vec<(usize, f32)> = pool.into_par_iter().filter_map(eval_slot).collect();
            #[cfg(not(feature = "parallel"))]
            let scored: Vec<(usize, f32)> = pool.into_iter().filter_map(eval_slot).collect();

            let best = if maximize {
                scored.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))
            } else {
                scored.into_iter().min_by(|a, b| a.1.total_cmp(&b.1))
            };

            if let Some((winner_idx, _)) = best
                && winner_idx != current.agents[slot]
            {
                current.agents[slot] = winner_idx;
                current.loadouts[slot] = dataset.agents[winner_idx].default_meta_loadout();
                improved = true;
            }
        }
        if !improved {
            break;
        }
    }
    Ok(current)
}

#[allow(clippy::too_many_arguments)]
fn build_comp_candidate(
    dataset: &OfficialDataset,
    engine: &CompiledEngine,
    team: CompiledTeam,
    enemy: CompiledTeam,
    bucket: TelemetryBucketKey,
    win_rate: f32,
    baseline_wr: f32,
    is_best: bool,
) -> CompCandidateResult {
    let profile = detect_team_profile(engine, team, bucket);
    let roster = TeamRoster {
        agents: [
            dataset.agents[team.agents[0]].id.clone(),
            dataset.agents[team.agents[1]].id.clone(),
            dataset.agents[team.agents[2]].id.clone(),
            dataset.agents[team.agents[3]].id.clone(),
            dataset.agents[team.agents[4]].id.clone(),
        ],
        loadouts: team.loadouts,
    };

    let mut notes: Vec<(f32, String)> = Vec::new();
    for &a_idx in &team.agents {
        let a = &dataset.agents[a_idx];
        for &b_idx in &enemy.agents {
            let b = &dataset.agents[b_idx];
            if is_best {
                let s = engine.counter_score(a_idx, b_idx);
                if s >= 0.35 {
                    let text = lookup_counter_reason(dataset, &a.id, &b.id)
                        .map(|r| format!("{} vs {}: {r}", a.name, b.name))
                        .unwrap_or_else(|| format!("{} pressures {}", a.name, b.name));
                    notes.push((s, text));
                }
            } else {
                let s = engine.counter_score(b_idx, a_idx);
                if s >= 0.35 {
                    let text = lookup_counter_reason(dataset, &b.id, &a.id)
                        .map(|r| format!("{} punished by {}: {r}", a.name, b.name))
                        .unwrap_or_else(|| format!("{} countered by {}", a.name, b.name));
                    notes.push((s, text));
                }
            }
        }
    }
    notes.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut highlights: Vec<String> = notes.into_iter().take(3).map(|(_, t)| t).collect();
    if highlights.is_empty() {
        highlights.push(if is_best {
            format!(
                "{} maximizes utility coverage and map edge against Team B.",
                profile.label
            )
        } else {
            format!(
                "{} lacks utility coverage and concedes map control to Team B.",
                profile.label
            )
        });
    }

    CompCandidateResult {
        roster,
        win_rate_a: win_rate,
        delta_vs_current: win_rate - baseline_wr,
        archetype_label: profile.label,
        highlights,
    }
}

fn effective_ban_set(
    dataset: &OfficialDataset,
    bucket: TelemetryBucketKey,
    manual_bans: &[String],
    auto_ban_top_4: bool,
) -> HashSet<String> {
    let mut bans: HashSet<String> = manual_bans.iter().cloned().collect();
    if !auto_ban_top_4 {
        return bans;
    }
    let Some(table) = dataset.telemetry_for(bucket) else {
        return bans;
    };
    let mut ranked: Vec<(&String, f32)> = table
        .entries
        .iter()
        .map(|(id, entry)| (id, entry.banrate))
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (agent_id, rate) in ranked.into_iter().take(4) {
        if rate > 0.0 {
            bans.insert(agent_id.clone());
        }
    }
    bans
}

fn build_swap_reasons(
    dataset: &OfficialDataset,
    engine: &CompiledEngine,
    cand_idx: usize,
    team_a: CompiledTeam,
    team_b: CompiledTeam,
    slot: usize,
) -> (String, String) {
    let cand = &dataset.agents[cand_idx];
    let best_counter = team_b
        .agents
        .iter()
        .map(|&e_idx| (engine.counter_score(cand_idx, e_idx), e_idx))
        .max_by(|a, b| a.0.total_cmp(&b.0));

    let primary = match best_counter {
        Some((score, e_idx)) if score >= 0.30 => {
            let enemy = &dataset.agents[e_idx];
            lookup_counter_reason(dataset, &cand.id, &enemy.id)
                .map(|r| format!("Counters {}: {r}", enemy.name))
                .unwrap_or_else(|| format!("Direct utility edge into {}", enemy.name))
        }
        _ => format!(
            "Improves utility coverage and map fit for slot {}",
            slot + 1
        ),
    };

    let best_syn = team_a
        .agents
        .iter()
        .enumerate()
        .filter(|(s, _)| *s != slot)
        .map(|(_, &a_idx)| (engine.synergy_score(cand_idx, a_idx), a_idx))
        .max_by(|a, b| a.0.total_cmp(&b.0));

    let secondary = match best_syn {
        Some((score, a_idx)) if score >= 0.32 => {
            let ally = &dataset.agents[a_idx];
            lookup_synergy_reason(dataset, &cand.id, &ally.id)
                .map(|r| format!("Synergizes with {}: {r}", ally.name))
                .unwrap_or_else(|| format!("Strong utility pairing with {}", ally.name))
        }
        _ => format!("Balances attack and defense conversion on {}", cand.name),
    };

    (primary, secondary)
}
