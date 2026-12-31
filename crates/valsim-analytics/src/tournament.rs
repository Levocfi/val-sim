#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use valsim_domain::{
    MetaComp, OfficialDataset, OverrideSet, TeamRoster, TelemetryBucketKey, curated_meta_comps,
};
use valsim_sim::{CompiledEngine, CompiledTeam, MatchupConfig, simulate_matchup};
use web_time::Instant;

use crate::error::AnalyticsError;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TournamentCacheKey {
    pub map_id: String,
    pub bucket: String,
    pub overrides_hash: String,
}

impl TournamentCacheKey {
    pub fn build(map_id: &str, bucket: TelemetryBucketKey, overrides: &OverrideSet) -> Self {
        let norm = TelemetryBucketKey::normalized(bucket.queue, bucket.region, bucket.tier);
        Self {
            map_id: map_id.to_string(),
            bucket: norm.key_string(),
            overrides_hash: overrides.cache_key(),
        }
    }

    pub fn key_string(&self) -> String {
        format!("{}|{}|{}", self.map_id, self.bucket, self.overrides_hash)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TournamentStanding {
    pub rank: usize,
    pub comp: MetaComp,
    pub avg_win_rate: f32,
    pub best_matchup_name: String,
    pub best_matchup_wr: f32,
    pub worst_matchup_name: String,
    pub worst_matchup_wr: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetaTournamentResult {
    pub cache_key: String,
    pub total_matches_simulated: u64,
    pub elapsed_ms: f64,
    pub standings: Vec<TournamentStanding>,
    pub matrix: Vec<Vec<f32>>,
}

/// Runs a full 12x12 round-robin Valorant pro-meta tournament (132 pairwise matchups).
pub fn run_meta_tournament(
    dataset: &OfficialDataset,
    engine: &CompiledEngine,
    map_id: &str,
    bucket: TelemetryBucketKey,
    overrides: &OverrideSet,
    trials_per_pair: u32,
) -> Result<MetaTournamentResult, AnalyticsError> {
    let started = Instant::now();
    let map_idx = engine.map_idx(map_id)?;
    let norm_bucket = TelemetryBucketKey::normalized(bucket.queue, bucket.region, bucket.tier);
    let trials = trials_per_pair.clamp(1_000, 30_000);

    let comps: Vec<MetaComp> = curated_meta_comps()
        .into_iter()
        .filter(|comp| comp.agents.iter().all(|id| dataset.agent(id).is_some()))
        .collect();

    let compiled: Vec<CompiledTeam> = comps
        .iter()
        .map(|comp| {
            let loadouts = [
                dataset
                    .agent(&comp.agents[0])
                    .map(|a| a.default_meta_loadout())
                    .unwrap_or_default(),
                dataset
                    .agent(&comp.agents[1])
                    .map(|a| a.default_meta_loadout())
                    .unwrap_or_default(),
                dataset
                    .agent(&comp.agents[2])
                    .map(|a| a.default_meta_loadout())
                    .unwrap_or_default(),
                dataset
                    .agent(&comp.agents[3])
                    .map(|a| a.default_meta_loadout())
                    .unwrap_or_default(),
                dataset
                    .agent(&comp.agents[4])
                    .map(|a| a.default_meta_loadout())
                    .unwrap_or_default(),
            ];
            let roster = TeamRoster {
                agents: comp.agents.clone(),
                loadouts,
            };
            engine.compile_team(&roster)
        })
        .collect::<Result<Vec<_>, _>>()?;

    let n = compiled.len();
    let mut pairs = Vec::with_capacity(n * n.saturating_sub(1));
    for i in 0..n {
        for j in 0..n {
            if i != j {
                pairs.push((i, j));
            }
        }
    }

    let eval_pair = |(i, j): (usize, usize)| {
        let sim = simulate_matchup(
            engine,
            compiled[i],
            compiled[j],
            MatchupConfig {
                map_idx,
                bucket: norm_bucket,
                trials,
                base_seed: 0x0006_0000 + (i as u64) * 31 + (j as u64),
            },
        )
        .ok()?;
        Some((i, j, sim.win_rate_a))
    };

    #[cfg(feature = "parallel")]
    let results: Vec<(usize, usize, f32)> = pairs.into_par_iter().filter_map(eval_pair).collect();
    #[cfg(not(feature = "parallel"))]
    let results: Vec<(usize, usize, f32)> = pairs.into_iter().filter_map(eval_pair).collect();

    let mut raw_matrix = vec![vec![0.50f32; n]; n];
    for (i, j, wr) in results {
        raw_matrix[i][j] = wr;
    }

    let mut order: Vec<(usize, f32)> = (0..n)
        .map(|i| {
            let sum: f32 = (0..n).filter(|&j| j != i).map(|j| raw_matrix[i][j]).sum();
            let avg = if n > 1 { sum / ((n - 1) as f32) } else { 0.50 };
            (i, avg)
        })
        .collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));

    let mut standings = Vec::with_capacity(n);
    let mut sorted_matrix = vec![vec![0.50f32; n]; n];

    for (new_i, &(orig_i, avg_wr)) in order.iter().enumerate() {
        let mut best_wr = -1.0f32;
        let mut best_name = String::new();
        let mut worst_wr = 2.0f32;
        let mut worst_name = String::new();

        for (new_j, &(orig_j, _)) in order.iter().enumerate() {
            let wr = raw_matrix[orig_i][orig_j];
            sorted_matrix[new_i][new_j] = wr;
            if orig_i == orig_j {
                continue;
            }
            if wr > best_wr {
                best_wr = wr;
                best_name = comps[orig_j].name.clone();
            }
            if wr < worst_wr {
                worst_wr = wr;
                worst_name = comps[orig_j].name.clone();
            }
        }

        standings.push(TournamentStanding {
            rank: new_i + 1,
            comp: comps[orig_i].clone(),
            avg_win_rate: avg_wr,
            best_matchup_name: best_name,
            best_matchup_wr: best_wr.max(0.0),
            worst_matchup_name: worst_name,
            worst_matchup_wr: worst_wr.min(1.0),
        });
    }

    let total_pairs = (n * n.saturating_sub(1)) as u64;
    let cache_key = TournamentCacheKey::build(map_id, norm_bucket, overrides).key_string();

    Ok(MetaTournamentResult {
        cache_key,
        total_matches_simulated: total_pairs * u64::from(trials),
        elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
        standings,
        matrix: sorted_matrix,
    })
}
