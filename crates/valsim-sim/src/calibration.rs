use std::collections::BTreeMap;

#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use valsim_domain::{AgentLoadoutSelection, OfficialDataset, Role, TelemetryBucketKey};

use crate::compiled::{CompiledEngine, CompiledTeam};
use crate::engine::{MatchupConfig, simulate_matchup};
use crate::rng::WyRand;

/// Stores calibrated residual power offsets for one telemetry bucket.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BucketCalibration {
    pub bucket: String,
    pub mae: f32,
    pub offsets: BTreeMap<String, f32>,
}

/// Stores calibrated residual power offsets across all Queue x Region x Tier buckets.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CalibrationBundle {
    pub dataset_fingerprint: String,
    pub buckets: BTreeMap<String, BucketCalibration>,
    #[serde(skip)]
    flat_offsets: BTreeMap<String, Vec<f32>>,
}

impl CalibrationBundle {
    /// Builds fast flat index arrays from serialized agent-ID offset maps.
    pub fn compile_flat(&mut self, agent_ids: &[String]) {
        self.flat_offsets.clear();
        for (bucket_key, cal) in &self.buckets {
            let mut vec = vec![0.0f32; agent_ids.len()];
            for (idx, aid) in agent_ids.iter().enumerate() {
                if let Some(&offset) = cal.offsets.get(aid) {
                    vec[idx] = offset;
                }
            }
            self.flat_offsets.insert(bucket_key.clone(), vec);
        }
    }

    #[inline]
    pub fn offset_for(&self, bucket: TelemetryBucketKey, agent_idx: usize) -> f32 {
        let key =
            TelemetryBucketKey::normalized(bucket.queue, bucket.region, bucket.tier).key_string();
        if let Some(vec) = self.flat_offsets.get(&key) {
            return vec.get(agent_idx).copied().unwrap_or(0.0);
        }
        0.0
    }

    #[inline]
    pub fn mae_for(&self, bucket: TelemetryBucketKey) -> f32 {
        let key =
            TelemetryBucketKey::normalized(bucket.queue, bucket.region, bucket.tier).key_string();
        self.buckets.get(&key).map(|b| b.mae).unwrap_or(0.0)
    }
}

/// Solves pick-rate-weighted equilibrium power offsets across every shard in `dataset`.
pub fn calibrate_all_buckets(
    dataset: &OfficialDataset,
    dataset_fingerprint: String,
) -> CalibrationBundle {
    let tables: Vec<_> = dataset.telemetry.values().collect();
    #[cfg(feature = "parallel")]
    let calibrated: Vec<(String, BucketCalibration)> = tables
        .into_par_iter()
        .map(|table| {
            let cal = calibrate_bucket(dataset, table.bucket);
            (table.bucket.key_string(), cal)
        })
        .collect();
    #[cfg(not(feature = "parallel"))]
    let calibrated: Vec<(String, BucketCalibration)> = tables
        .into_iter()
        .map(|table| {
            let cal = calibrate_bucket(dataset, table.bucket);
            (table.bucket.key_string(), cal)
        })
        .collect();

    let mut buckets = BTreeMap::new();
    for (key, cal) in calibrated {
        buckets.insert(key, cal);
    }

    let agent_ids: Vec<String> = dataset.agents.iter().map(|a| a.id.clone()).collect();
    let mut bundle = CalibrationBundle {
        dataset_fingerprint,
        buckets,
        flat_offsets: BTreeMap::new(),
    };
    bundle.compile_flat(&agent_ids);
    bundle
}

/// Solves per-agent equilibrium power offsets for one shard against a pick-rate-weighted field.
pub fn calibrate_bucket(
    dataset: &OfficialDataset,
    bucket: TelemetryBucketKey,
) -> BucketCalibration {
    let key = TelemetryBucketKey::normalized(bucket.queue, bucket.region, bucket.tier);
    let Some(table) = dataset.telemetry_for(key) else {
        return BucketCalibration {
            bucket: key.key_string(),
            mae: 0.0,
            offsets: BTreeMap::new(),
        };
    };

    let Ok(mut engine) =
        CompiledEngine::compile(dataset, &Default::default(), CalibrationBundle::default())
    else {
        return BucketCalibration {
            bucket: key.key_string(),
            mae: 0.0,
            offsets: BTreeMap::new(),
        };
    };

    let agent_count = engine.agent_count;
    let map_idx = 0usize;

    let mut duelists = Vec::new();
    let mut initiators = Vec::new();
    let mut controllers = Vec::new();
    let mut sentinels = Vec::new();
    let mut all_pool = Vec::new();
    let mut targets = vec![0.50f32; agent_count];

    for (idx, agent) in dataset.agents.iter().enumerate() {
        let rate = table.entries.get(&agent.id).copied();
        let wr = rate
            .map(|r| (r.winrate / 100.0).clamp(0.38, 0.62))
            .unwrap_or(0.50);
        let pr = rate.map(|r| r.pickrate.max(0.5)).unwrap_or(2.0);
        targets[idx] = wr;
        all_pool.push((idx, pr));
        match agent.role {
            Role::Duelist => duelists.push((idx, pr)),
            Role::Initiator => initiators.push((idx, pr)),
            Role::Controller => controllers.push((idx, pr)),
            Role::Sentinel => sentinels.push((idx, pr)),
        }
    }

    if duelists.is_empty()
        || initiators.is_empty()
        || controllers.is_empty()
        || sentinels.is_empty()
        || all_pool.len() < 5
    {
        return BucketCalibration {
            bucket: key.key_string(),
            mae: 0.0,
            offsets: BTreeMap::new(),
        };
    }

    let defaults: Vec<AgentLoadoutSelection> = dataset
        .agents
        .iter()
        .map(|a| a.default_meta_loadout())
        .collect();

    let sample_matchups = 32usize;
    let mut rng = WyRand::new(hash_key(&key.key_string()));
    let mut contexts: Vec<Vec<(CompiledTeam, CompiledTeam)>> = Vec::with_capacity(agent_count);

    for (agent_idx, compiled) in engine.agents.iter().enumerate() {
        let mut pairs = Vec::with_capacity(sample_matchups);
        for _ in 0..sample_matchups {
            let flex_role = pick_flex_role(&mut rng);
            let team_a = sample_team_with_agent(
                agent_idx,
                compiled.role,
                flex_role,
                &duelists,
                &initiators,
                &controllers,
                &sentinels,
                &all_pool,
                &defaults,
                &mut rng,
            );
            let team_b = sample_random_team(
                flex_role,
                &duelists,
                &initiators,
                &controllers,
                &sentinels,
                &all_pool,
                &defaults,
                &mut rng,
            );
            pairs.push((team_a, team_b));
        }
        contexts.push(pairs);
    }

    let mut offsets = vec![0.0f32; agent_count];
    let mut last_mae = 0.0f32;

    for iter in 0..10usize {
        engine
            .calibration
            .flat_offsets
            .insert(key.key_string(), offsets.clone());

        let step = 0.36 - (iter as f32) * 0.022;
        let trials_per_pair: u32 = if iter < 6 { 100 } else { 200 };
        let mut abs_err_sum = 0.0f32;
        let mut next_offsets = offsets.clone();

        for (agent_idx, pairs) in contexts.iter().enumerate() {
            let mut sim_wr_sum = 0.0f32;
            for (pair_idx, &(team_a, team_b)) in pairs.iter().enumerate() {
                let res = simulate_matchup(
                    &engine,
                    team_a,
                    team_b,
                    MatchupConfig {
                        map_idx,
                        bucket: key,
                        trials: trials_per_pair,
                        base_seed: 0x2000_0000 + (agent_idx as u64) * 97 + (pair_idx as u64) * 13,
                    },
                );
                if let Ok(tel) = res {
                    sim_wr_sum += tel.win_rate_a;
                }
            }
            let sim_wr = sim_wr_sum / (pairs.len() as f32);
            let err = targets[agent_idx] - sim_wr;
            abs_err_sum += err.abs() * 100.0;
            next_offsets[agent_idx] = (offsets[agent_idx] + err * step).clamp(-1.0, 1.0);
        }

        // Zero-center offsets within each role so matched-role calibration stays well-conditioned.
        for role in [
            Role::Duelist,
            Role::Initiator,
            Role::Controller,
            Role::Sentinel,
        ] {
            let mut sum = 0.0f32;
            let mut count = 0usize;
            for (idx, compiled) in engine.agents.iter().enumerate() {
                if compiled.role == role {
                    sum += next_offsets[idx];
                    count += 1;
                }
            }
            if count > 0 {
                let mean = sum / (count as f32);
                for (idx, compiled) in engine.agents.iter().enumerate() {
                    if compiled.role == role {
                        next_offsets[idx] -= mean;
                    }
                }
            }
        }
        offsets = next_offsets;
        last_mae = abs_err_sum / (agent_count as f32);
    }

    let mut offset_map = BTreeMap::new();
    for (idx, agent) in dataset.agents.iter().enumerate() {
        offset_map.insert(agent.id.clone(), offsets[idx]);
    }

    BucketCalibration {
        bucket: key.key_string(),
        mae: last_mae,
        offsets: offset_map,
    }
}

#[allow(clippy::too_many_arguments)]
fn sample_team_with_agent(
    fixed: usize,
    fixed_role: Role,
    flex_role: Role,
    duelists: &[(usize, f32)],
    initiators: &[(usize, f32)],
    controllers: &[(usize, f32)],
    sentinels: &[(usize, f32)],
    all_pool: &[(usize, f32)],
    defaults: &[AgentLoadoutSelection],
    rng: &mut WyRand,
) -> CompiledTeam {
    let mut chosen = Vec::with_capacity(5);
    let d = if fixed_role == Role::Duelist {
        fixed
    } else {
        pick_weighted(duelists, &chosen, rng)
    };
    chosen.push(d);
    let i = if fixed_role == Role::Initiator {
        fixed
    } else {
        pick_weighted(initiators, &chosen, rng)
    };
    chosen.push(i);
    let c = if fixed_role == Role::Controller {
        fixed
    } else {
        pick_weighted(controllers, &chosen, rng)
    };
    chosen.push(c);
    let s = if fixed_role == Role::Sentinel {
        fixed
    } else {
        pick_weighted(sentinels, &chosen, rng)
    };
    chosen.push(s);
    let flex = pick_from_role(
        flex_role,
        duelists,
        initiators,
        controllers,
        sentinels,
        all_pool,
        &chosen,
        rng,
    );

    let agents = [d, i, c, s, flex];
    let loadouts = [
        defaults[d],
        defaults[i],
        defaults[c],
        defaults[s],
        defaults[flex],
    ];
    CompiledTeam { agents, loadouts }
}

#[allow(clippy::too_many_arguments)]
fn sample_random_team(
    flex_role: Role,
    duelists: &[(usize, f32)],
    initiators: &[(usize, f32)],
    controllers: &[(usize, f32)],
    sentinels: &[(usize, f32)],
    all_pool: &[(usize, f32)],
    defaults: &[AgentLoadoutSelection],
    rng: &mut WyRand,
) -> CompiledTeam {
    let mut chosen = Vec::with_capacity(5);
    let d = pick_weighted(duelists, &chosen, rng);
    chosen.push(d);
    let i = pick_weighted(initiators, &chosen, rng);
    chosen.push(i);
    let c = pick_weighted(controllers, &chosen, rng);
    chosen.push(c);
    let s = pick_weighted(sentinels, &chosen, rng);
    chosen.push(s);
    let flex = pick_from_role(
        flex_role,
        duelists,
        initiators,
        controllers,
        sentinels,
        all_pool,
        &chosen,
        rng,
    );

    let agents = [d, i, c, s, flex];
    let loadouts = [
        defaults[d],
        defaults[i],
        defaults[c],
        defaults[s],
        defaults[flex],
    ];
    CompiledTeam { agents, loadouts }
}

fn pick_flex_role(rng: &mut WyRand) -> Role {
    let roll = rng.next_f32();
    if roll < 0.30 {
        Role::Duelist
    } else if roll < 0.58 {
        Role::Initiator
    } else if roll < 0.80 {
        Role::Controller
    } else {
        Role::Sentinel
    }
}

#[allow(clippy::too_many_arguments)]
fn pick_from_role(
    role: Role,
    duelists: &[(usize, f32)],
    initiators: &[(usize, f32)],
    controllers: &[(usize, f32)],
    sentinels: &[(usize, f32)],
    all_pool: &[(usize, f32)],
    exclude: &[usize],
    rng: &mut WyRand,
) -> usize {
    let pool = match role {
        Role::Duelist => duelists,
        Role::Initiator => initiators,
        Role::Controller => controllers,
        Role::Sentinel => sentinels,
    };
    if pool.iter().any(|(idx, _)| !exclude.contains(idx)) {
        return pick_weighted(pool, exclude, rng);
    }
    pick_weighted(all_pool, exclude, rng)
}

fn pick_weighted(pool: &[(usize, f32)], exclude: &[usize], rng: &mut WyRand) -> usize {
    let total: f32 = pool
        .iter()
        .filter(|(idx, _)| !exclude.contains(idx))
        .map(|(_, w)| *w)
        .sum();
    let mut draw = rng.next_f32() * total.max(0.001);
    for &(idx, w) in pool {
        if exclude.contains(&idx) {
            continue;
        }
        draw -= w;
        if draw <= 0.0 {
            return idx;
        }
    }
    pool.iter()
        .find(|(idx, _)| !exclude.contains(idx))
        .map(|(idx, _)| *idx)
        .unwrap_or(pool[0].0)
}

fn hash_key(input: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for byte in input.as_bytes() {
        h ^= u64::from(*byte);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use valsim_domain::{
        Agent, AgentRateEntry, MapInfo, Queue, RankTier, Region, TelemetryTable,
        build_agent_loadouts, default_agent_profile, map_tactical_spec, synthesize_counter_matrix,
        synthesize_synergy_matrix,
    };

    fn sample_dataset() -> OfficialDataset {
        let roster = [
            ("jett", "Jett", Role::Duelist),
            ("raze", "Raze", Role::Duelist),
            ("sova", "Sova", Role::Initiator),
            ("kayo", "KAY/O", Role::Initiator),
            ("breach", "Breach", Role::Initiator),
            ("omen", "Omen", Role::Controller),
            ("viper", "Viper", Role::Controller),
            ("cypher", "Cypher", Role::Sentinel),
            ("killjoy", "Killjoy", Role::Sentinel),
            ("clove", "Clove", Role::Controller),
        ];
        let mut agents = Vec::new();
        let mut entries = BTreeMap::new();
        for (id, name, role) in roster {
            let profile = default_agent_profile(id, role);
            let loadouts = build_agent_loadouts(id, name, role, profile.flags);
            entries.insert(
                id.to_string(),
                AgentRateEntry {
                    winrate: profile.base_winrate,
                    pickrate: profile.base_pickrate,
                    banrate: profile.base_banrate,
                },
            );
            agents.push(Agent {
                id: id.to_string(),
                name: name.to_string(),
                role,
                description: String::new(),
                portrait_url: String::new(),
                role_icon_url: String::new(),
                playstyle_tags: profile.playstyle_tags,
                stats: profile.stats,
                flags: profile.flags,
                abilities: Vec::new(),
                loadouts,
            });
        }
        let counters = synthesize_counter_matrix(&agents);
        let synergies = synthesize_synergy_matrix(&agents);
        let spec = map_tactical_spec("ascent", "A/B Sites");
        let bucket =
            TelemetryBucketKey::normalized(Queue::Competitive, Region::Americas, RankTier::All);
        let mut telemetry = BTreeMap::new();
        telemetry.insert(bucket.key_string(), TelemetryTable { bucket, entries });

        OfficialDataset {
            synced_at_utc: "2026-12-31T00:00:00Z".to_string(),
            patch_version: "13.11".to_string(),
            branch: "release-13.11".to_string(),
            agents,
            counters,
            synergies,
            maps: vec![MapInfo {
                id: "ascent".to_string(),
                name: "Ascent".to_string(),
                layout: spec.layout,
                splash_url: String::new(),
                attack_bias: spec.attack_bias,
                archetype_favor: spec.archetype_favor,
                agent_winrates: BTreeMap::new(),
            }],
            telemetry,
        }
    }

    #[test]
    fn mr12_mirror_matchup_converges_near_fifty_percent() {
        let ds = sample_dataset();
        let Ok(engine) =
            CompiledEngine::compile(&ds, &Default::default(), CalibrationBundle::default())
        else {
            panic!("engine compilation should succeed");
        };
        let team = CompiledTeam {
            agents: [0, 2, 3, 5, 8],
            loadouts: [AgentLoadoutSelection::default(); 5],
        };
        let bucket =
            TelemetryBucketKey::normalized(Queue::Competitive, Region::Americas, RankTier::All);
        let Ok(sim) = simulate_matchup(
            &engine,
            team,
            team,
            MatchupConfig {
                map_idx: 0,
                bucket,
                trials: 30_000,
                base_seed: 99,
            },
        ) else {
            panic!("simulation should succeed");
        };
        assert!(
            (sim.win_rate_a - 0.50).abs() < 0.02,
            "mirror WR was {}",
            sim.win_rate_a
        );
        assert!(sim.ci_low <= sim.win_rate_a && sim.win_rate_a <= sim.ci_high);
        assert!(sim.avg_ults_a > 0.0 && sim.avg_ults_b > 0.0);
    }

    #[test]
    fn equilibrium_calibration_converges_below_two_percent_mae() {
        let ds = sample_dataset();
        let bucket =
            TelemetryBucketKey::normalized(Queue::Competitive, Region::Americas, RankTier::All);
        let cal = calibrate_bucket(&ds, bucket);
        assert_eq!(cal.offsets.len(), ds.agents.len());
        assert!(
            cal.mae < 2.0,
            "MAE was {} | offsets={:?}",
            cal.mae,
            cal.offsets
        );
    }
}
