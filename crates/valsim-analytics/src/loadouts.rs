#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use valsim_domain::{
    AbilityInfo, AgentLoadoutSelection, LoadoutOption, OfficialDataset, Role, TeamRoster,
    TelemetryBucketKey,
};
use valsim_sim::{CompiledEngine, MatchupConfig, simulate_matchup};
use web_time::Instant;

use crate::error::AnalyticsError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadoutBuildScore {
    pub selection: AgentLoadoutSelection,
    pub eco_name: String,
    pub full_buy_name: String,
    pub win_rate_a: f32,
    pub delta_vs_current: f32,
    pub is_meta_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentLoadoutOptimization {
    pub slot: usize,
    pub agent_id: String,
    pub agent_name: String,
    pub current: AgentLoadoutSelection,
    pub optimal: AgentLoadoutSelection,
    pub optimal_eco_name: String,
    pub optimal_buy_name: String,
    pub eco_delta_wr: f32,
    pub buy_delta_wr: f32,
    pub is_counter_build: bool,
    pub phase_note: String,
    pub justification_bullets: Vec<String>,
    pub switch_triggers: Vec<String>,
    pub ranked_builds: Vec<LoadoutBuildScore>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamLoadoutOptimizationResult {
    pub current_win_rate: f32,
    pub optimal_win_rate: f32,
    pub total_loadout_swing: f32,
    pub deviations_from_meta: usize,
    pub elapsed_ms: f64,
    pub optimal_loadouts: [AgentLoadoutSelection; 5],
    pub agents: Vec<AgentLoadoutOptimization>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CompendiumFilter {
    pub role: Option<Role>,
    pub query: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentCompendiumEntry {
    pub agent_id: String,
    pub agent_name: String,
    pub role: Role,
    pub description: String,
    pub portrait_url: String,
    pub playstyle_tags: Vec<String>,
    pub abilities: Vec<AbilityInfo>,
    pub loadouts: Vec<LoadoutOption>,
}

/// Evaluates all 4 `[Eco/Pistol, Full-Buy]` builds per agent (20 total) via CRN MR12 simulations.
pub fn optimize_team_loadouts(
    dataset: &OfficialDataset,
    engine: &CompiledEngine,
    team_a_roster: &TeamRoster,
    team_b_roster: &TeamRoster,
    map_id: &str,
    bucket: TelemetryBucketKey,
    trials: u32,
) -> Result<TeamLoadoutOptimizationResult, AnalyticsError> {
    let started = Instant::now();
    let team_a = engine.compile_team(team_a_roster)?;
    let team_b = engine.compile_team(team_b_roster)?;
    let map_idx = engine.map_idx(map_id)?;
    let norm_bucket = TelemetryBucketKey::normalized(bucket.queue, bucket.region, bucket.tier);
    let eval_trials = trials.clamp(6_000, 40_000);
    let seed = 0x0005_0005_5641_4c53_u64;

    let current_sim = simulate_matchup(
        engine,
        team_a,
        team_b,
        MatchupConfig {
            map_idx,
            bucket: norm_bucket,
            trials: eval_trials,
            base_seed: seed,
        },
    )?;

    let pairs: Vec<(usize, AgentLoadoutSelection)> = (0..5usize)
        .flat_map(|slot| {
            [
                AgentLoadoutSelection {
                    eco: 0,
                    full_buy: 0,
                },
                AgentLoadoutSelection {
                    eco: 0,
                    full_buy: 1,
                },
                AgentLoadoutSelection {
                    eco: 1,
                    full_buy: 0,
                },
                AgentLoadoutSelection {
                    eco: 1,
                    full_buy: 1,
                },
            ]
            .into_iter()
            .map(move |sel| (slot, sel))
        })
        .collect();

    let eval_pair = |(slot, sel): (usize, AgentLoadoutSelection)| {
        let mut candidate = team_a;
        candidate.loadouts[slot] = sel;
        let sim = simulate_matchup(
            engine,
            candidate,
            team_b,
            MatchupConfig {
                map_idx,
                bucket: norm_bucket,
                trials: eval_trials,
                base_seed: seed,
            },
        )
        .ok()?;
        Some((slot, sel, sim.win_rate_a))
    };

    #[cfg(feature = "parallel")]
    let evals: Vec<(usize, AgentLoadoutSelection, f32)> =
        pairs.into_par_iter().filter_map(eval_pair).collect();
    #[cfg(not(feature = "parallel"))]
    let evals: Vec<(usize, AgentLoadoutSelection, f32)> =
        pairs.into_iter().filter_map(eval_pair).collect();

    let mut agent_reports = Vec::with_capacity(5);
    let mut optimal_loadouts = team_a.loadouts;
    let mut deviations_from_meta = 0usize;

    for slot in 0..5usize {
        let agent_idx = team_a.agents[slot];
        let agent = &dataset.agents[agent_idx];
        let meta_default = agent.default_meta_loadout();

        let mut scores = [0.0f32; 4];
        for &(s, sel, wr) in &evals {
            if s == slot {
                let code = usize::from(sel.eco) * 2 + usize::from(sel.full_buy);
                scores[code] = wr;
            }
        }

        let mut builds = Vec::with_capacity(4);
        for eco in 0..=1u8 {
            for full_buy in 0..=1u8 {
                let code = usize::from(eco) * 2 + usize::from(full_buy);
                let sel = AgentLoadoutSelection { eco, full_buy };
                builds.push(LoadoutBuildScore {
                    selection: sel,
                    eco_name: agent.loadouts[usize::from(eco)].name.clone(),
                    full_buy_name: agent.loadouts[2 + usize::from(full_buy)].name.clone(),
                    win_rate_a: scores[code],
                    delta_vs_current: scores[code] - current_sim.win_rate_a,
                    is_meta_default: sel == meta_default,
                });
            }
        }
        builds.sort_by(|a, b| b.win_rate_a.total_cmp(&a.win_rate_a));

        let best_sel = builds[0].selection;
        optimal_loadouts[slot] = best_sel;
        let is_counter_build = best_sel != meta_default;
        if is_counter_build {
            deviations_from_meta += 1;
        }

        let best_code = usize::from(best_sel.eco) * 2 + usize::from(best_sel.full_buy);
        let alt_eco_code = usize::from(1 - best_sel.eco) * 2 + usize::from(best_sel.full_buy);
        let alt_buy_code = usize::from(best_sel.eco) * 2 + usize::from(1 - best_sel.full_buy);
        let eco_delta_wr = scores[best_code] - scores[alt_eco_code];
        let buy_delta_wr = scores[best_code] - scores[alt_buy_code];

        let opt_eco = &agent.loadouts[usize::from(best_sel.eco)];
        let alt_eco = &agent.loadouts[usize::from(1 - best_sel.eco)];
        let opt_buy = &agent.loadouts[2 + usize::from(best_sel.full_buy)];
        let alt_buy = &agent.loadouts[2 + usize::from(1 - best_sel.full_buy)];

        agent_reports.push(AgentLoadoutOptimization {
            slot,
            agent_id: agent.id.clone(),
            agent_name: agent.name.clone(),
            current: team_a.loadouts[slot],
            optimal: best_sel,
            optimal_eco_name: opt_eco.name.clone(),
            optimal_buy_name: opt_buy.name.clone(),
            eco_delta_wr,
            buy_delta_wr,
            is_counter_build,
            phase_note:
                "Pistol & Eco rounds use Eco Stance | Gun rounds (3,900c+) use Full-Buy Stance"
                    .to_string(),
            justification_bullets: vec![
                format!(
                    "Eco/Pistol ({}): {}",
                    opt_eco.name, opt_eco.guide.decision_rule
                ),
                format!(
                    "Full-Buy ({}): {}",
                    opt_buy.name, opt_buy.guide.decision_rule
                ),
            ],
            switch_triggers: vec![
                format!(
                    "Swap Eco to {} against {}",
                    alt_eco.name,
                    alt_eco
                        .guide
                        .best_against
                        .first()
                        .map(String::as_str)
                        .unwrap_or("opposing buy cadence")
                ),
                format!(
                    "Swap Full-Buy to {} against {}",
                    alt_buy.name,
                    alt_buy
                        .guide
                        .best_against
                        .first()
                        .map(String::as_str)
                        .unwrap_or("shifted sightline fights")
                ),
            ],
            ranked_builds: builds,
        });
    }

    let mut optimal_team = team_a;
    optimal_team.loadouts = optimal_loadouts;
    let optimal_sim = simulate_matchup(
        engine,
        optimal_team,
        team_b,
        MatchupConfig {
            map_idx,
            bucket: norm_bucket,
            trials: eval_trials,
            base_seed: seed,
        },
    )?;

    Ok(TeamLoadoutOptimizationResult {
        current_win_rate: current_sim.win_rate_a,
        optimal_win_rate: optimal_sim.win_rate_a,
        total_loadout_swing: optimal_sim.win_rate_a - current_sim.win_rate_a,
        deviations_from_meta,
        elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
        optimal_loadouts,
        agents: agent_reports,
    })
}

/// Filters the complete 30-agent ability and buy-stance reference compendium.
pub fn search_agent_compendium(
    dataset: &OfficialDataset,
    filter: &CompendiumFilter,
) -> Vec<AgentCompendiumEntry> {
    let q = filter.query.trim().to_ascii_lowercase();
    let mut entries = Vec::new();

    for agent in &dataset.agents {
        if let Some(role) = filter.role
            && agent.role != role
        {
            continue;
        }

        let agent_match = q.is_empty()
            || agent.name.to_ascii_lowercase().contains(&q)
            || agent.id.to_ascii_lowercase().contains(&q)
            || agent.description.to_ascii_lowercase().contains(&q)
            || agent
                .playstyle_tags
                .iter()
                .any(|t| t.to_ascii_lowercase().contains(&q))
            || agent.abilities.iter().any(|ab| {
                ab.name.to_ascii_lowercase().contains(&q)
                    || ab.description.to_ascii_lowercase().contains(&q)
            })
            || agent.loadouts.iter().any(|lo| {
                lo.name.to_ascii_lowercase().contains(&q)
                    || lo.description.to_ascii_lowercase().contains(&q)
            });

        if !agent_match {
            continue;
        }

        entries.push(AgentCompendiumEntry {
            agent_id: agent.id.clone(),
            agent_name: agent.name.clone(),
            role: agent.role,
            description: agent.description.clone(),
            portrait_url: agent.portrait_url.clone(),
            playstyle_tags: agent.playstyle_tags.clone(),
            abilities: agent.abilities.clone(),
            loadouts: agent.loadouts.to_vec(),
        });
    }

    entries
}
