#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use valsim_domain::{Queue, TelemetryBucketKey, UtilityFlags};
use web_time::Instant;

use crate::compiled::{CompiledAgent, CompiledEngine, CompiledMap, CompiledTeam};
use crate::error::SimError;
use crate::rng::WyRand;

/// Configures one 5v5 MR12 Valorant Monte Carlo matchup evaluation.
#[derive(Debug, Clone, Copy)]
pub struct MatchupConfig {
    pub map_idx: usize,
    pub bucket: TelemetryBucketKey,
    pub trials: u32,
    pub base_seed: u64,
}

/// Captures complete MR12 round, half-split, pistol, first-blood, post-plant, and ult telemetry.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SimulationTelemetry {
    pub win_rate_a: f32,
    pub ci_low: f32,
    pub ci_high: f32,
    pub round_win_rate_a: f32,
    pub attack_win_rate_a: f32,
    pub defense_win_rate_a: f32,
    pub pistol_win_rate_a: f32,
    pub first_blood_rate_a: f32,
    pub first_blood_rate_b: f32,
    pub post_plant_win_rate_a: f32,
    pub avg_ults_a: f32,
    pub avg_ults_b: f32,
    pub calibration_mae: f32,
    pub trials: u32,
    pub elapsed_ms: f64,
    pub matches_per_sec: f64,
}

/// Reports the 8 signed tactical attribution factors from Team A's perspective.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct AttributionBreakdown {
    pub agent_counters: f32,
    pub team_synergy: f32,
    pub map_fit: f32,
    pub tactical_rps: f32,
    pub loadout_edge: f32,
    pub utility_coverage: f32,
    pub economy_pistol: f32,
    pub firepower_clutch: f32,
}

/// Describes a team's detected tactical style, utility checklist, and aggregate output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamUtilityProfile {
    pub label: String,
    pub execute_pct: f32,
    pub default_pct: f32,
    pub control_pct: f32,
    pub entry_rating: f32,
    pub anchor_rating: f32,
    pub util_rating: f32,
    pub missing_utility: Vec<String>,
}

/// Reports results of the built-in multi-threaded CPU throughput benchmark.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BenchmarkResult {
    pub trials: u32,
    pub elapsed_ms: f64,
    pub matches_per_sec: f64,
    pub threads: usize,
    pub sample_win_rate: f32,
}

#[derive(Debug, Clone, Copy)]
struct RankModifiers {
    aim_scale: f32,
    skill_ceiling_weight: f32,
    coordination: f32,
    util_discipline: f32,
    round_sigma: f32,
}

impl RankModifiers {
    #[inline]
    fn for_bucket(bucket: TelemetryBucketKey) -> Self {
        let s = match bucket.queue {
            Queue::Unrated => 0.34,
            Queue::Competitive => bucket.tier.skill_index(),
        };
        Self {
            aim_scale: 0.76 + 0.38 * s,
            skill_ceiling_weight: -0.05 + 0.14 * s,
            coordination: 0.68 + 0.52 * s,
            util_discipline: 0.64 + 0.56 * s,
            round_sigma: 1.04 - 0.22 * s,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct TeamBuyState {
    entry_power: f32,
    first_blood: f32,
    anchor_power: f32,
    post_plant: f32,
    retake_power: f32,
    util_impact: f32,
    trade_clutch: f32,
    eco_resilience: f32,
    ult_gain_per_round: f32,
    ult_impact: f32,
    power_offset: f32,
    archetype: [f32; 3],
    smokes: f32,
    flashes: f32,
    recon: f32,
    flank_watch: f32,
    stall: f32,
    op_synergy: f32,
    anti_op: f32,
    suppress: f32,
    post_plant_util: f32,
    coverage_score: f32,
}

/// Precomputed Attack/Defense x Eco/Full-Buy round phase expectations for zero-alloc hot loops.
/// Indexing: `side` (`0 = Team A Attacks`, `1 = Team A Defends`), `buy` (`0 = Eco/Pistol`, `1 = Full Buy`).
#[derive(Debug, Clone, Copy)]
struct PrecomputedRoundModel {
    control_mu: [[f32; 2]; 2],
    execute_mu: [[f32; 2]; 2],
    postplant_mu: [[f32; 2]; 2],
    fb_prob_a: [[f32; 2]; 2],
    fb_prob_b: [[f32; 2]; 2],
    ult_gain_a: f32,
    ult_gain_b: f32,
    ult_power_a: f32,
    ult_power_b: f32,
    sigma: f32,
}

#[derive(Debug, Default, Clone, Copy)]
struct ChunkAccum {
    wins_a: u64,
    rounds_total: u64,
    rounds_won_a: u64,
    attack_rounds: u64,
    attack_won_a: u64,
    defense_rounds: u64,
    defense_won_a: u64,
    pistol_rounds: u64,
    pistol_won_a: u64,
    fb_a: u64,
    fb_b: u64,
    postplant_won_a: u64,
    ults_a: u64,
    ults_b: u64,
}

impl ChunkAccum {
    #[inline]
    fn merge(self, other: Self) -> Self {
        Self {
            wins_a: self.wins_a + other.wins_a,
            rounds_total: self.rounds_total + other.rounds_total,
            rounds_won_a: self.rounds_won_a + other.rounds_won_a,
            attack_rounds: self.attack_rounds + other.attack_rounds,
            attack_won_a: self.attack_won_a + other.attack_won_a,
            defense_rounds: self.defense_rounds + other.defense_rounds,
            defense_won_a: self.defense_won_a + other.defense_won_a,
            pistol_rounds: self.pistol_rounds + other.pistol_rounds,
            pistol_won_a: self.pistol_won_a + other.pistol_won_a,
            fb_a: self.fb_a + other.fb_a,
            fb_b: self.fb_b + other.fb_b,
            postplant_won_a: self.postplant_won_a + other.postplant_won_a,
            ults_a: self.ults_a + other.ults_a,
            ults_b: self.ults_b + other.ults_b,
        }
    }
}

/// Computes exact 95% Wilson score confidence bounds in `[0.0, 1.0]`.
pub fn wilson_ci_95(wins: u64, trials: u64) -> (f32, f32) {
    if trials == 0 {
        return (0.0, 1.0);
    }
    let n = trials as f64;
    let p = (wins as f64) / n;
    let z = 1.959_963_984_540_054_f64;
    let z2 = z * z;
    let denom = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denom;
    let margin = (z / denom) * ((p * (1.0 - p) / n) + (z2 / (4.0 * n * n))).sqrt();
    (
        (center - margin).clamp(0.0, 1.0) as f32,
        (center + margin).clamp(0.0, 1.0) as f32,
    )
}

/// Executes a lock-free multi-threaded MR12 Valorant Monte Carlo matchup simulation.
pub fn simulate_matchup(
    engine: &CompiledEngine,
    team_a: CompiledTeam,
    team_b: CompiledTeam,
    cfg: MatchupConfig,
) -> Result<SimulationTelemetry, SimError> {
    if cfg.trials == 0 {
        return Err(SimError::ZeroTrials);
    }
    let started = Instant::now();
    let model = build_round_model(engine, team_a, team_b, cfg.map_idx, cfg.bucket);

    let chunk_size: u32 = if cfg.trials >= 200_000 { 16_384 } else { 4_096 };
    let num_chunks = cfg.trials.div_ceil(chunk_size);

    let run_single_chunk = |chunk_idx: u32| {
        let start = chunk_idx * chunk_size;
        let count = (cfg.trials - start).min(chunk_size);
        let chunk_seed = cfg
            .base_seed
            .wrapping_add((chunk_idx as u64).wrapping_mul(0x517c_c1b7_2722_0a95));
        run_chunk(&model, count, chunk_seed)
    };

    #[cfg(feature = "parallel")]
    let totals = (0..num_chunks)
        .into_par_iter()
        .map(run_single_chunk)
        .reduce(ChunkAccum::default, ChunkAccum::merge);

    #[cfg(not(feature = "parallel"))]
    let totals = (0..num_chunks)
        .map(run_single_chunk)
        .fold(ChunkAccum::default(), ChunkAccum::merge);

    let elapsed_s = started.elapsed().as_secs_f64().max(1e-9);
    let trials_f = f64::from(cfg.trials);
    let rounds_f = (totals.rounds_total.max(1)) as f64;
    let atk_f = (totals.attack_rounds.max(1)) as f64;
    let def_f = (totals.defense_rounds.max(1)) as f64;
    let pis_f = (totals.pistol_rounds.max(1)) as f64;
    let (ci_low, ci_high) = wilson_ci_95(totals.wins_a, u64::from(cfg.trials));

    Ok(SimulationTelemetry {
        win_rate_a: (totals.wins_a as f64 / trials_f) as f32,
        ci_low,
        ci_high,
        round_win_rate_a: (totals.rounds_won_a as f64 / rounds_f) as f32,
        attack_win_rate_a: (totals.attack_won_a as f64 / atk_f) as f32,
        defense_win_rate_a: (totals.defense_won_a as f64 / def_f) as f32,
        pistol_win_rate_a: (totals.pistol_won_a as f64 / pis_f) as f32,
        first_blood_rate_a: (totals.fb_a as f64 / rounds_f) as f32,
        first_blood_rate_b: (totals.fb_b as f64 / rounds_f) as f32,
        post_plant_win_rate_a: (totals.postplant_won_a as f64 / rounds_f) as f32,
        avg_ults_a: (totals.ults_a as f64 / trials_f) as f32,
        avg_ults_b: (totals.ults_b as f64 / trials_f) as f32,
        calibration_mae: engine.calibration_mae(cfg.bucket),
        trials: cfg.trials,
        elapsed_ms: elapsed_s * 1000.0,
        matches_per_sec: trials_f / elapsed_s,
    })
}

/// Runs the hot-loop MR12 attack/defense half-swap economy model without heap allocations.
#[inline]
fn run_chunk(model: &PrecomputedRoundModel, count: u32, seed: u64) -> ChunkAccum {
    let mut rng = WyRand::new(seed);
    let mut acc = ChunkAccum::default();
    let sigma = model.sigma;

    for match_idx in 0..count {
        let start_side = (match_idx & 1) as usize;
        let mut score_a = 0u8;
        let mut score_b = 0u8;
        let mut econ_a = 800i32;
        let mut econ_b = 800i32;
        let mut loss_streak_a = 0u8;
        let mut loss_streak_b = 0u8;
        let mut ult_bank_a = 0.0f32;
        let mut ult_bank_b = 0.0f32;

        // MR12 regulation (24 rounds) plus up to 6 overtime rounds.
        for round in 0..30u8 {
            let is_pistol = round == 0 || round == 12;
            if is_pistol {
                econ_a = 800;
                econ_b = 800;
                loss_streak_a = 0;
                loss_streak_b = 0;
                ult_bank_a = 0.0;
                ult_bank_b = 0.0;
            }
            if round >= 24 {
                econ_a = 5000;
                econ_b = 5000;
            }

            // Alternates starting side across trials so regulation and OT remain side-symmetric.
            let side = if round < 12 {
                start_side
            } else if round < 24 {
                1 - start_side
            } else {
                (start_side + usize::from(round - 24)) % 2
            };

            let buy_a = is_pistol || econ_a < 3900;
            let buy_b = is_pistol || econ_b < 3900;
            let buy_stage = if is_pistol || (buy_a && buy_b) {
                0usize
            } else {
                1usize
            };
            let econ_diff = if is_pistol {
                0.0
            } else if !buy_a && buy_b {
                0.56
            } else if buy_a && !buy_b {
                -0.56
            } else {
                0.0
            };

            // Phase 1: Early map control and opening duel (First Blood).
            let control_score = model.control_mu[side][buy_stage]
                + econ_diff * 0.45
                + rng.next_normal() * (sigma * 0.65);
            let fb_roll = rng.next_f32();
            let fb_a = model.fb_prob_a[side][buy_stage];
            let fb_b = model.fb_prob_b[side][buy_stage];
            let fb_bonus = if fb_roll < fb_a {
                acc.fb_a += 1;
                0.44
            } else if fb_roll < fb_a + fb_b {
                acc.fb_b += 1;
                -0.44
            } else {
                0.0
            };

            // Phase 2: Site execute, utility trade, and ultimate expenditure.
            ult_bank_a += model.ult_gain_a;
            ult_bank_b += model.ult_gain_b;
            let mut ult_swing = 0.0f32;
            if !is_pistol && ult_bank_a >= 1.0 {
                let spend = ult_bank_a.floor().min(2.0);
                ult_bank_a -= spend;
                acc.ults_a += spend as u64;
                ult_swing += spend * model.ult_power_a;
            }
            if !is_pistol && ult_bank_b >= 1.0 {
                let spend = ult_bank_b.floor().min(2.0);
                ult_bank_b -= spend;
                acc.ults_b += spend as u64;
                ult_swing -= spend * model.ult_power_b;
            }

            let execute_score = model.execute_mu[side][buy_stage]
                + econ_diff * 0.70
                + fb_bonus
                + ult_swing
                + rng.next_normal() * (sigma * 0.82);

            // Phase 3: Post-plant & retake conversion.
            let postplant_score = model.postplant_mu[side][buy_stage]
                + econ_diff * 0.35
                + rng.next_normal() * (sigma * 0.72);
            if postplant_score >= 0.0 {
                acc.postplant_won_a += 1;
            }

            let round_total = 0.26 * control_score + 0.44 * execute_score + 0.30 * postplant_score;
            let a_won = round_total >= 0.0;

            acc.rounds_total += 1;
            if side == 0 {
                acc.attack_rounds += 1;
            } else {
                acc.defense_rounds += 1;
            }
            if is_pistol {
                acc.pistol_rounds += 1;
            }

            if a_won {
                acc.rounds_won_a += 1;
                if side == 0 {
                    acc.attack_won_a += 1;
                } else {
                    acc.defense_won_a += 1;
                }
                if is_pistol {
                    acc.pistol_won_a += 1;
                }
                score_a += 1;
                loss_streak_a = 0;
                loss_streak_b = (loss_streak_b + 1).min(2);
                econ_a = (econ_a - if buy_a { 800 } else { 3200 } + 3300).clamp(1900, 9000);
                econ_b = (econ_b - if buy_b { 700 } else { 3900 }
                    + 1900
                    + i32::from(loss_streak_b) * 500)
                    .clamp(1900, 9000);
                ult_bank_b += 0.12;
            } else {
                score_b += 1;
                loss_streak_b = 0;
                loss_streak_a = (loss_streak_a + 1).min(2);
                econ_b = (econ_b - if buy_b { 800 } else { 3200 } + 3300).clamp(1900, 9000);
                econ_a = (econ_a - if buy_a { 700 } else { 3900 }
                    + 1900
                    + i32::from(loss_streak_a) * 500)
                    .clamp(1900, 9000);
                ult_bank_a += 0.12;
            }

            // Win condition: first to 13 in regulation, or win by 2 in overtime.
            if round < 24 {
                if score_a == 13 || score_b == 13 {
                    break;
                }
            } else if score_a.abs_diff(score_b) >= 2 && (score_a >= 14 || score_b >= 14) {
                break;
            }
        }

        let a_won_match = if score_a != score_b {
            score_a > score_b
        } else {
            rng.next_f32() < 0.5
        };
        if a_won_match {
            acc.wins_a += 1;
        }
    }

    acc
}

fn build_round_model(
    engine: &CompiledEngine,
    team_a: CompiledTeam,
    team_b: CompiledTeam,
    map_idx: usize,
    bucket: TelemetryBucketKey,
) -> PrecomputedRoundModel {
    let rank = RankModifiers::for_bucket(bucket);
    let map = &engine.maps[map_idx];

    let counter_edge = pairwise_counter_edge(engine, team_a, team_b);
    let synergy_edge =
        pairwise_synergy_edge(engine, team_a) - pairwise_synergy_edge(engine, team_b);
    let map_agent_edge = map_agent_wr_edge(map, team_a) - map_agent_wr_edge(map, team_b);

    let mut control_mu = [[0.0f32; 2]; 2];
    let mut execute_mu = [[0.0f32; 2]; 2];
    let mut postplant_mu = [[0.0f32; 2]; 2];
    let mut fb_prob_a = [[0.24f32; 2]; 2];
    let mut fb_prob_b = [[0.24f32; 2]; 2];

    let a_states = [
        aggregate_team_buy(engine, team_a, 0, bucket, &rank),
        aggregate_team_buy(engine, team_a, 1, bucket, &rank),
    ];
    let b_states = [
        aggregate_team_buy(engine, team_b, 0, bucket, &rank),
        aggregate_team_buy(engine, team_b, 1, bucket, &rank),
    ];

    for side in 0..2usize {
        let map_side_bias = if side == 0 {
            map.attack_bias
        } else {
            -map.attack_bias
        };
        for buy in 0..2usize {
            let a = a_states[buy];
            let b = b_states[buy];

            let map_arch_edge = (dot3(a.archetype, map.archetype_favor)
                - dot3(b.archetype, map.archetype_favor))
                * 0.50;
            let rps_edge = archetype_rps_edge(a.archetype, b.archetype) * 0.38;
            let cov_edge = (a.coverage_score - b.coverage_score) * 0.42 * rank.util_discipline;
            let eco_edge = if buy == 0 {
                (a.eco_resilience - b.eco_resilience) / 110.0
            } else {
                0.0
            };

            let op_edge_a =
                (a.op_synergy - b.anti_op * 0.75).max(0.0) * (if buy == 1 { 18.0 } else { 4.0 });
            let op_edge_b =
                (b.op_synergy - a.anti_op * 0.75).max(0.0) * (if buy == 1 { 18.0 } else { 4.0 });

            let ctrl_a = (a.first_blood * 0.65 + a.recon * 22.0 + a.flank_watch * 14.0 + op_edge_a)
                * rank.aim_scale;
            let ctrl_b = (b.first_blood * 0.65 + b.recon * 22.0 + b.flank_watch * 14.0 + op_edge_b)
                * rank.aim_scale;
            control_mu[side][buy] = ((ctrl_a - ctrl_b) / 210.0)
                + map_side_bias * 1.4
                + map_arch_edge * 0.60
                + eco_edge * 0.6
                + (a.power_offset - b.power_offset) * 0.45;

            fb_prob_a[side][buy] = (0.24 + (ctrl_a - ctrl_b) / 1800.0).clamp(0.14, 0.40);
            fb_prob_b[side][buy] = (0.24 + (ctrl_b - ctrl_a) / 1800.0).clamp(0.14, 0.40);

            // Attack vs Defense asymmetry: Attack uses entry/flash/smokes; Defense uses anchor/stall/suppress.
            let (exec_a, exec_b) = if side == 0 {
                (
                    a.entry_power * 0.65
                        + a.util_impact * 0.35
                        + (a.smokes + a.flashes) * 18.0 * rank.coordination,
                    b.anchor_power * 0.65
                        + b.util_impact * 0.35
                        + (b.stall + b.suppress + b.flank_watch) * 17.0 * rank.util_discipline,
                )
            } else {
                (
                    a.anchor_power * 0.65
                        + a.util_impact * 0.35
                        + (a.stall + a.suppress + a.flank_watch) * 17.0 * rank.util_discipline,
                    b.entry_power * 0.65
                        + b.util_impact * 0.35
                        + (b.smokes + b.flashes) * 18.0 * rank.coordination,
                )
            };

            execute_mu[side][buy] = ((exec_a - exec_b) / 220.0)
                + map_side_bias * 1.8
                + counter_edge * 0.55
                + synergy_edge * 0.42 * rank.coordination
                + rps_edge
                + map_arch_edge
                + map_agent_edge * 1.15
                + cov_edge
                + eco_edge
                + (a.power_offset - b.power_offset);

            let (pp_a, pp_b) = if side == 0 {
                (
                    a.post_plant * 0.65 + a.trade_clutch * 0.35 + a.post_plant_util * 18.0,
                    b.retake_power * 0.65 + b.trade_clutch * 0.35 + (b.flashes + b.recon) * 16.0,
                )
            } else {
                (
                    a.retake_power * 0.65 + a.trade_clutch * 0.35 + (a.flashes + a.recon) * 16.0,
                    b.post_plant * 0.65 + b.trade_clutch * 0.35 + b.post_plant_util * 18.0,
                )
            };

            postplant_mu[side][buy] = ((pp_a - pp_b) / 215.0)
                + map_side_bias * 0.9
                + counter_edge * 0.25
                + synergy_edge * 0.25
                + map_agent_edge * 0.60
                + (a.power_offset - b.power_offset) * 0.85;
        }
    }

    PrecomputedRoundModel {
        control_mu,
        execute_mu,
        postplant_mu,
        fb_prob_a,
        fb_prob_b,
        ult_gain_a: a_states[1].ult_gain_per_round.clamp(0.28, 0.72),
        ult_gain_b: b_states[1].ult_gain_per_round.clamp(0.28, 0.72),
        ult_power_a: 0.22 + a_states[1].ult_impact * 0.14,
        ult_power_b: 0.22 + b_states[1].ult_impact * 0.14,
        sigma: rank.round_sigma,
    }
}

fn aggregate_team_buy(
    engine: &CompiledEngine,
    team: CompiledTeam,
    buy_stage: usize,
    bucket: TelemetryBucketKey,
    rank: &RankModifiers,
) -> TeamBuyState {
    use UtilityFlags as F;

    let mut entry_power = 0.0f32;
    let mut first_blood = 0.0f32;
    let mut anchor_power = 0.0f32;
    let mut post_plant = 0.0f32;
    let mut retake_power = 0.0f32;
    let mut util_impact = 0.0f32;
    let mut trade_clutch = 0.0f32;
    let mut eco_resilience = 0.0f32;
    let mut ult_gain_sum = 0.0f32;
    let mut ult_impact = 0.0f32;
    let mut power_offset = 0.0f32;
    let mut archetype = [0.0f32; 3];

    let mut smokes = 0.0f32;
    let mut flashes = 0.0f32;
    let mut recon = 0.0f32;
    let mut flank_watch = 0.0f32;
    let mut stall = 0.0f32;
    let mut op_synergy = 0.0f32;
    let mut anti_op = 0.0f32;
    let mut suppress = 0.0f32;
    let mut post_plant_util = 0.0f32;

    for slot in 0..5usize {
        let agent_idx = team.agents[slot];
        let agent: &CompiledAgent = &engine.agents[agent_idx];
        let mut s = agent.stats;
        let mut flags = agent.flags;
        let mut extra_skill = 0.0f32;

        let loadout = if buy_stage == 0 {
            agent.loadouts[usize::from(team.loadouts[slot].eco.min(1))]
        } else {
            agent.loadouts[2 + usize::from(team.loadouts[slot].full_buy.min(1))]
        };
        s.entry_power += loadout.delta.entry_power;
        s.first_blood += loadout.delta.first_blood;
        s.anchor_power += loadout.delta.anchor_power;
        s.post_plant += loadout.delta.post_plant;
        s.retake_power += loadout.delta.retake_power;
        s.util_impact += loadout.delta.util_impact;
        s.eco_resilience += loadout.delta.eco_resilience;
        s.trade_clutch += loadout.delta.trade_clutch;
        extra_skill += loadout.delta.skill_scaling;
        flags = flags.union(loadout.granted_flags);

        let skill_delta = (s.rank_scaling + extra_skill - 0.68) * rank.skill_ceiling_weight;
        let power_mult = (s.base_power + skill_delta).clamp(0.75, 1.35);

        entry_power += s.entry_power * power_mult;
        first_blood += s.first_blood * power_mult;
        anchor_power += s.anchor_power * power_mult;
        post_plant += s.post_plant * power_mult;
        retake_power += s.retake_power * power_mult;
        util_impact += s.util_impact;
        trade_clutch += s.trade_clutch * power_mult;
        eco_resilience += s.eco_resilience;
        ult_gain_sum += 1.65 / s.ult_orbs.max(5.0);
        ult_impact += s.ult_impact;
        power_offset += (s.base_power - 1.0) * 1.10
            + engine.calibration_offset(bucket, agent_idx)
            + skill_delta * 1.20;

        archetype[0] += s.archetype[0] * 0.2;
        archetype[1] += s.archetype[1] * 0.2;
        archetype[2] += s.archetype[2] * 0.2;

        if flags.contains(F::SMOKES) {
            smokes += 1.0;
        }
        if flags.contains(F::FLASH) {
            flashes += 1.0;
        }
        if flags.contains(F::RECON_INFO) {
            recon += 1.0;
        }
        if flags.contains(F::FLANK_WATCH) {
            flank_watch += 1.0;
        }
        if flags.contains(F::STALL_MOLLY) {
            stall += 1.0;
        }
        if flags.contains(F::OP_SYNERGY) {
            op_synergy += 1.0;
        }
        if flags.contains(F::ANTI_OP) {
            anti_op += 1.0;
        }
        if flags.contains(F::SUPPRESS_EMP) {
            suppress += 1.0;
        }
        if flags.contains(F::POST_PLANT) {
            post_plant_util += 1.0;
        }
    }

    // Core Valorant utility checklist: Smokes (mandatory), Flash, Recon Info, and Flank Watch.
    let mut coverage_score = 0.0f32;
    coverage_score += if smokes >= 1.0 { 0.40 } else { -0.55 };
    coverage_score += if flashes >= 1.0 { 0.22 } else { -0.20 };
    coverage_score += if recon >= 1.0 { 0.20 } else { -0.15 };
    coverage_score += if flank_watch >= 1.0 { 0.18 } else { -0.12 };

    TeamBuyState {
        entry_power,
        first_blood,
        anchor_power,
        post_plant,
        retake_power,
        util_impact,
        trade_clutch,
        eco_resilience,
        ult_gain_per_round: ult_gain_sum * 0.46,
        ult_impact: ult_impact * 0.2,
        power_offset,
        archetype,
        smokes,
        flashes,
        recon,
        flank_watch,
        stall,
        op_synergy,
        anti_op,
        suppress,
        post_plant_util,
        coverage_score,
    }
}

fn pairwise_counter_edge(engine: &CompiledEngine, a: CompiledTeam, b: CompiledTeam) -> f32 {
    let mut sum = 0.0f32;
    for &ha in &a.agents {
        for &hb in &b.agents {
            sum += engine.counter_score(ha, hb);
            sum -= engine.counter_score(hb, ha);
        }
    }
    sum * 0.095
}

fn pairwise_synergy_edge(engine: &CompiledEngine, team: CompiledTeam) -> f32 {
    let mut sum = 0.0f32;
    for i in 0..5usize {
        for j in (i + 1)..5usize {
            sum += engine.synergy_score(team.agents[i], team.agents[j]);
        }
    }
    sum * 0.085
}

fn map_agent_wr_edge(map: &CompiledMap, team: CompiledTeam) -> f32 {
    let mut sum = 0.0f32;
    for &a in &team.agents {
        sum += map.agent_wr_delta[a];
    }
    sum * 0.25
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Evaluates Execute > Control > Default Split > Execute tactical RPS edge.
#[inline]
fn archetype_rps_edge(a: [f32; 3], b: [f32; 3]) -> f32 {
    let adv_a = a[0] * b[1] + a[1] * b[2] + a[2] * b[0];
    let adv_b = b[0] * a[1] + b[1] * a[2] + b[2] * a[0];
    adv_a - adv_b
}

/// Computes the 8-factor signed attribution breakdown from Team A's perspective.
pub fn compute_attribution(
    engine: &CompiledEngine,
    team_a: CompiledTeam,
    team_b: CompiledTeam,
    map_idx: usize,
    bucket: TelemetryBucketKey,
) -> AttributionBreakdown {
    let rank = RankModifiers::for_bucket(bucket);
    let map = &engine.maps[map_idx];
    let a_eco = aggregate_team_buy(engine, team_a, 0, bucket, &rank);
    let b_eco = aggregate_team_buy(engine, team_b, 0, bucket, &rank);
    let a_buy = aggregate_team_buy(engine, team_a, 1, bucket, &rank);
    let b_buy = aggregate_team_buy(engine, team_b, 1, bucket, &rank);

    let agent_counters = pairwise_counter_edge(engine, team_a, team_b) * 14.0;
    let team_synergy =
        (pairwise_synergy_edge(engine, team_a) - pairwise_synergy_edge(engine, team_b)) * 12.0;
    let map_fit = ((dot3(a_buy.archetype, map.archetype_favor)
        - dot3(b_buy.archetype, map.archetype_favor))
        * 10.0)
        + (map_agent_wr_edge(map, team_a) - map_agent_wr_edge(map, team_b)) * 18.0;
    let tactical_rps = archetype_rps_edge(a_buy.archetype, b_buy.archetype) * 11.0;

    let loadout_score = |team: CompiledTeam| -> f32 {
        team.agents
            .iter()
            .enumerate()
            .map(|(slot, &idx)| {
                let eco = engine.agents[idx].loadouts[usize::from(team.loadouts[slot].eco.min(1))];
                let buy = engine.agents[idx].loadouts
                    [2 + usize::from(team.loadouts[slot].full_buy.min(1))];
                (eco.delta.first_blood + eco.delta.util_impact + eco.delta.eco_resilience) * 0.15
                    + (buy.delta.first_blood
                        + buy.delta.anchor_power
                        + buy.delta.entry_power
                        + buy.delta.trade_clutch)
                        * 0.20
            })
            .sum()
    };
    let loadout_edge = (loadout_score(team_a) - loadout_score(team_b)) * 0.45;
    let utility_coverage = (a_buy.coverage_score - b_buy.coverage_score) * 5.0
        + (a_buy.util_impact - b_buy.util_impact) / 28.0;
    let economy_pistol = (a_eco.eco_resilience - b_eco.eco_resilience) / 24.0;
    let firepower_clutch = ((a_buy.first_blood + a_buy.trade_clutch + a_buy.entry_power)
        - (b_buy.first_blood + b_buy.trade_clutch + b_buy.entry_power))
        / 38.0;

    AttributionBreakdown {
        agent_counters,
        team_synergy,
        map_fit,
        tactical_rps,
        loadout_edge,
        utility_coverage,
        economy_pistol,
        firepower_clutch,
    }
}

/// Detects a team's tactical comp archetype, utility coverage gaps, and aggregate ratings.
pub fn detect_team_profile(
    engine: &CompiledEngine,
    team: CompiledTeam,
    bucket: TelemetryBucketKey,
) -> TeamUtilityProfile {
    let rank = RankModifiers::for_bucket(bucket);
    let state = aggregate_team_buy(engine, team, 1, bucket, &rank);
    let total = (state.archetype[0] + state.archetype[1] + state.archetype[2]).max(0.001);
    let execute_pct = (state.archetype[0] / total) * 100.0;
    let default_pct = (state.archetype[1] / total) * 100.0;
    let control_pct = (state.archetype[2] / total) * 100.0;

    let label = if state.smokes >= 2.0 {
        "Double Controller"
    } else if execute_pct >= 44.0 {
        "Fast Execute"
    } else if default_pct >= 40.0 {
        "Default Split"
    } else if control_pct >= 40.0 {
        "Site Control"
    } else {
        "Balanced Flex"
    };

    let mut missing_utility = Vec::new();
    if state.smokes < 1.0 {
        missing_utility.push("No Smokes".to_string());
    }
    if state.flashes < 1.0 {
        missing_utility.push("No Flash".to_string());
    }
    if state.recon < 1.0 {
        missing_utility.push("No Recon Info".to_string());
    }
    if state.flank_watch < 1.0 {
        missing_utility.push("No Flank Watch".to_string());
    }

    TeamUtilityProfile {
        label: label.to_string(),
        execute_pct,
        default_pct,
        control_pct,
        entry_rating: state.entry_power / 5.0,
        anchor_rating: state.anchor_power / 5.0,
        util_rating: state.util_impact / 5.0,
        missing_utility,
    }
}

/// Runs the built-in multi-threaded CPU throughput benchmark (default 2,000,000 MR12 matches).
pub fn run_throughput_benchmark(
    engine: &CompiledEngine,
    team_a: CompiledTeam,
    team_b: CompiledTeam,
    map_idx: usize,
    bucket: TelemetryBucketKey,
    trials: u32,
) -> Result<BenchmarkResult, SimError> {
    let sim = simulate_matchup(
        engine,
        team_a,
        team_b,
        MatchupConfig {
            map_idx,
            bucket,
            trials,
            base_seed: 0x0056_414c_5349_2026,
        },
    )?;
    #[cfg(feature = "parallel")]
    let threads = rayon::current_num_threads();
    #[cfg(not(feature = "parallel"))]
    let threads = 1usize;

    Ok(BenchmarkResult {
        trials: sim.trials,
        elapsed_ms: sim.elapsed_ms,
        matches_per_sec: sim.matches_per_sec,
        threads,
        sample_win_rate: sim.win_rate_a,
    })
}
