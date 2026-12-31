#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use valsim_domain::{
    COMPETITIVE_RANKS, OfficialDataset, Queue, RankTier, TeamRoster, TelemetryBucketKey,
};
use valsim_sim::{
    AttributionBreakdown, CompiledEngine, MatchupConfig, SimulationTelemetry, TeamUtilityProfile,
    compute_attribution, detect_team_profile, simulate_matchup,
};

use crate::error::AnalyticsError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum MatchupVerdict {
    Favored,
    Even,
    Countered,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchupAnalysisRequest {
    pub team_a: TeamRoster,
    pub team_b: TeamRoster,
    pub map_id: String,
    pub bucket: TelemetryBucketKey,
    pub trials: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CrossRankPoint {
    pub tier: RankTier,
    pub win_rate_a: f32,
    pub ci_low: f32,
    pub ci_high: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentImpactScore {
    pub agent_id: String,
    pub agent_name: String,
    pub slot: usize,
    pub net_score: f32,
    pub counter_notes: Vec<String>,
    pub synergy_notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchupAnalysisResult {
    pub telemetry: SimulationTelemetry,
    pub verdict: MatchupVerdict,
    pub attribution: AttributionBreakdown,
    pub profile_a: TeamUtilityProfile,
    pub profile_b: TeamUtilityProfile,
    pub impact_a: Vec<AgentImpactScore>,
    pub impact_b: Vec<AgentImpactScore>,
    pub cross_rank_curve: Vec<CrossRankPoint>,
}

/// Runs live 5v5 MR12 matchup simulation, attribution, utility audit, impact scoring, and 9-rank curve.
pub fn analyze_matchup(
    dataset: &OfficialDataset,
    engine: &CompiledEngine,
    req: &MatchupAnalysisRequest,
) -> Result<MatchupAnalysisResult, AnalyticsError> {
    let team_a = engine.compile_team(&req.team_a)?;
    let team_b = engine.compile_team(&req.team_b)?;
    let map_idx = engine.map_idx(&req.map_id)?;
    let bucket =
        TelemetryBucketKey::normalized(req.bucket.queue, req.bucket.region, req.bucket.tier);
    let trials = req.trials.clamp(1_000, 2_000_000);

    let telemetry = simulate_matchup(
        engine,
        team_a,
        team_b,
        MatchupConfig {
            map_idx,
            bucket,
            trials,
            base_seed: 0x0001_0001_5641_4c53,
        },
    )?;

    let verdict = if telemetry.win_rate_a >= 0.525 {
        MatchupVerdict::Favored
    } else if telemetry.win_rate_a <= 0.475 {
        MatchupVerdict::Countered
    } else {
        MatchupVerdict::Even
    };

    let attribution = compute_attribution(engine, team_a, team_b, map_idx, bucket);
    let profile_a = detect_team_profile(engine, team_a, bucket);
    let profile_b = detect_team_profile(engine, team_b, bucket);
    let impact_a = compute_agent_impacts(dataset, engine, &req.team_a.agents, &req.team_b.agents);
    let impact_b = compute_agent_impacts(dataset, engine, &req.team_b.agents, &req.team_a.agents);

    let curve_trials = (trials / 5).clamp(6_000, 30_000);
    let eval_tier = |&tier: &RankTier| {
        let tier_bucket = TelemetryBucketKey::normalized(Queue::Competitive, bucket.region, tier);
        let sim = simulate_matchup(
            engine,
            team_a,
            team_b,
            MatchupConfig {
                map_idx,
                bucket: tier_bucket,
                trials: curve_trials,
                base_seed: 0x0002_0002_5641_4c53,
            },
        )
        .ok()?;
        Some(CrossRankPoint {
            tier,
            win_rate_a: sim.win_rate_a,
            ci_low: sim.ci_low,
            ci_high: sim.ci_high,
        })
    };

    #[cfg(feature = "parallel")]
    let cross_rank_curve: Vec<CrossRankPoint> =
        COMPETITIVE_RANKS.par_iter().filter_map(eval_tier).collect();
    #[cfg(not(feature = "parallel"))]
    let cross_rank_curve: Vec<CrossRankPoint> =
        COMPETITIVE_RANKS.iter().filter_map(eval_tier).collect();

    Ok(MatchupAnalysisResult {
        telemetry,
        verdict,
        attribution,
        profile_a,
        profile_b,
        impact_a,
        impact_b,
        cross_rank_curve,
    })
}

fn compute_agent_impacts(
    dataset: &OfficialDataset,
    engine: &CompiledEngine,
    allies: &[String; 5],
    enemies: &[String; 5],
) -> Vec<AgentImpactScore> {
    let mut results = Vec::with_capacity(5);
    for (slot, agent_id) in allies.iter().enumerate() {
        let Ok(a_idx) = engine.agent_idx(agent_id) else {
            continue;
        };
        let agent_name = dataset
            .agent(agent_id)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| agent_id.clone());

        let mut net_score = 0.0f32;
        let mut counter_entries: Vec<(f32, String)> = Vec::new();
        let mut synergy_entries: Vec<(f32, String)> = Vec::new();

        for enemy_id in enemies {
            let Ok(e_idx) = engine.agent_idx(enemy_id) else {
                continue;
            };
            let enemy_name = dataset
                .agent(enemy_id)
                .map(|a| a.name.as_str())
                .unwrap_or(enemy_id.as_str());
            let adv = engine.counter_score(a_idx, e_idx);
            let disadv = engine.counter_score(e_idx, a_idx);
            net_score += adv - disadv;

            if adv >= 0.35 {
                let note = lookup_counter_reason(dataset, agent_id, enemy_id)
                    .map(|r| format!("Counters {enemy_name}: {r}"))
                    .unwrap_or_else(|| format!("Counters {enemy_name}"));
                counter_entries.push((adv, note));
            }
            if disadv >= 0.35 {
                let note = lookup_counter_reason(dataset, enemy_id, agent_id)
                    .map(|r| format!("Pressured by {enemy_name}: {r}"))
                    .unwrap_or_else(|| format!("Pressured by {enemy_name}"));
                counter_entries.push((disadv, note));
            }
        }

        for (other_slot, ally_id) in allies.iter().enumerate() {
            if other_slot == slot {
                continue;
            }
            let Ok(al_idx) = engine.agent_idx(ally_id) else {
                continue;
            };
            let syn = engine.synergy_score(a_idx, al_idx);
            net_score += syn * 0.45;
            if syn >= 0.40 {
                let ally_name = dataset
                    .agent(ally_id)
                    .map(|a| a.name.as_str())
                    .unwrap_or(ally_id.as_str());
                let note = lookup_synergy_reason(dataset, agent_id, ally_id)
                    .map(|r| format!("Synergy with {ally_name}: {r}"))
                    .unwrap_or_else(|| format!("Synergy with {ally_name}"));
                synergy_entries.push((syn, note));
            }
        }

        counter_entries.sort_by(|a, b| b.0.total_cmp(&a.0));
        synergy_entries.sort_by(|a, b| b.0.total_cmp(&a.0));

        results.push(AgentImpactScore {
            agent_id: agent_id.clone(),
            agent_name,
            slot,
            net_score,
            counter_notes: counter_entries
                .into_iter()
                .take(2)
                .map(|(_, n)| n)
                .collect(),
            synergy_notes: synergy_entries
                .into_iter()
                .take(2)
                .map(|(_, n)| n)
                .collect(),
        });
    }
    results
}

pub(crate) fn lookup_counter_reason<'a>(
    dataset: &'a OfficialDataset,
    src: &str,
    dst: &str,
) -> Option<&'a str> {
    dataset
        .counters
        .iter()
        .find(|r| r.source_id == src && r.target_id == dst)
        .map(|r| r.reason.as_str())
}

pub(crate) fn lookup_synergy_reason<'a>(
    dataset: &'a OfficialDataset,
    a: &str,
    b: &str,
) -> Option<&'a str> {
    dataset
        .synergies
        .iter()
        .find(|r| (r.source_id == a && r.target_id == b) || (r.source_id == b && r.target_id == a))
        .map(|r| r.reason.as_str())
}
