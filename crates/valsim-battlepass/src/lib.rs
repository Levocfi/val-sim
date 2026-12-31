use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MAIN_TRACK_MAX_TIER: u32 = 50;
pub const EPILOGUE_MAX_TIER: u32 = 55;
pub const EPILOGUE_XP_PER_TIER: u64 = 36_500;
pub const DAILY_CHECKPOINT_XP: u64 = 1_000;
pub const MAX_DAILY_CHECKPOINTS: u32 = 4;
pub const MISSIONS_PER_WEEK: u32 = 3;

/// Represents validation failures on Valorant Act Battle Pass planner inputs.
#[derive(Debug, Error)]
pub enum BattlePassError {
    #[error("current tier must be between 1 and {EPILOGUE_MAX_TIER}, got {0}")]
    InvalidCurrentTier(u32),
    #[error("target tier must be between 1 and {EPILOGUE_MAX_TIER}, got {0}")]
    InvalidTargetTier(u32),
    #[error("current tier XP must be under {max} for tier {tier}, got {got}")]
    InvalidTierXp { tier: u32, max: u64, got: u64 },
    #[error("days remaining must be at least 1, got {0}")]
    ZeroDaysRemaining(u32),
    #[error("average rounds per match must be between 1.0 and 30.0, got {0}")]
    InvalidRounds(f32),
    #[error("average match minutes must be between 1.0 and 90.0, got {0}")]
    InvalidMatchMinutes(f32),
    #[error("win rate percentage must be between 0.0 and 100.0, got {0}")]
    InvalidWinRate(f32),
}

/// Identifies the Valorant game mode used to estimate match XP and duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum ValModePreset {
    Competitive,
    Unrated,
    Swiftplay,
    SpikeRush,
    TeamDeathmatch,
    Deathmatch,
}

impl ValModePreset {
    /// Computes raw match XP before percentage boosts (rounds played x 100 + rounds won x 200 for MR12/Swiftplay).
    pub fn raw_match_xp(self, avg_rounds: f32, win_rate_pct: f32) -> f32 {
        let wr = (win_rate_pct / 100.0).clamp(0.0, 1.0);
        match self {
            Self::Competitive | Self::Unrated => {
                let played = avg_rounds.clamp(13.0, 28.0);
                let won = played * (0.38 + 0.24 * wr);
                played * 100.0 + won * 200.0
            }
            Self::Swiftplay => {
                let played = avg_rounds.clamp(5.0, 9.0);
                let won = played * (0.38 + 0.24 * wr);
                played * 100.0 + won * 200.0
            }
            Self::SpikeRush => 1_000.0,
            Self::TeamDeathmatch => 1_000.0,
            Self::Deathmatch => 900.0,
        }
    }

    /// Returns typical average match length in minutes including agent select.
    pub const fn default_minutes(self) -> f32 {
        match self {
            Self::Competitive => 36.0,
            Self::Unrated => 33.0,
            Self::Swiftplay => 13.0,
            Self::SpikeRush => 8.0,
            Self::TeamDeathmatch => 9.0,
            Self::Deathmatch => 7.0,
        }
    }

    /// Returns typical average rounds played per match.
    pub const fn default_rounds(self) -> f32 {
        match self {
            Self::Competitive | Self::Unrated => 21.0,
            Self::Swiftplay => 7.5,
            Self::SpikeRush => 5.5,
            Self::TeamDeathmatch | Self::Deathmatch => 1.0,
        }
    }
}

/// Summarizes whether the player's planned daily games will finish the Act Battle Pass in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum PaceStatus {
    Complete,
    GuaranteedByMissions,
    OnPace,
    Tight,
    Behind,
}

/// Stores all user-editable Valorant Act Battle Pass progress, missions, and boost settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BattlePassPlan {
    pub current_tier: u32,
    pub current_tier_xp: u64,
    pub target_tier: u32,
    pub days_remaining: u32,

    // Daily Checkpoints (4 x 1,000 XP = 4,000 XP/day).
    pub dailies_done_today: u32,
    pub planned_dailies_per_day: u32,

    // Weekly Missions (3 per week, non-expiring Act backlog + upcoming weeks).
    pub weekly_missions_backlog_left: u32,
    pub future_weekly_resets: u32,
    pub planned_missions_per_future_week: u32,
    pub avg_xp_per_weekly_mission: u64,

    // Flat event/act bonus XP.
    pub event_bonus_xp: u64,

    // Mode and stackable match XP boosts.
    pub mode_preset: ValModePreset,
    pub avg_rounds_per_match: f32,
    pub avg_match_minutes: f32,
    pub win_rate_pct: f32,
    pub premium_bp_boost: bool,
    /// Party size `1..=5`: 1=0%, 2=+8%, 3=+12%, 4=+16%, 5=+20% Squad Boost.
    pub squad_size: u32,
    pub game_pass_boost: bool,

    // Planned daily match count for final tier projection.
    pub planned_games_per_day: f32,
}

impl Default for BattlePassPlan {
    fn default() -> Self {
        Self {
            current_tier: 1,
            current_tier_xp: 0,
            target_tier: 50,
            days_remaining: 45,
            dailies_done_today: 0,
            planned_dailies_per_day: 4,
            weekly_missions_backlog_left: 3,
            future_weekly_resets: 6,
            planned_missions_per_future_week: 3,
            avg_xp_per_weekly_mission: 18_000,
            event_bonus_xp: 0,
            mode_preset: ValModePreset::Competitive,
            avg_rounds_per_match: ValModePreset::Competitive.default_rounds(),
            avg_match_minutes: ValModePreset::Competitive.default_minutes(),
            win_rate_pct: 50.0,
            premium_bp_boost: true,
            squad_size: 1,
            game_pass_boost: false,
            planned_games_per_day: 2.0,
        }
    }
}

/// Returns the XP required to advance from `tier` to `tier + 1` (exact Valorant progressive curve).
pub const fn xp_to_complete_tier(next_tier: u32) -> u64 {
    if next_tier <= 1 {
        return 0;
    }
    if next_tier <= MAIN_TRACK_MAX_TIER {
        // Tier 2 = 2,000 XP, increasing by +750 XP per tier up to Tier 50 = 38,000 XP.
        return 2_000 + 750 * (next_tier as u64 - 2);
    }
    if next_tier <= EPILOGUE_MAX_TIER {
        return EPILOGUE_XP_PER_TIER;
    }
    0
}

/// Returns cumulative Act XP from Tier 1 (0 XP) up to reaching `tier` with `tier_xp` progress toward `tier + 1`.
pub fn cumulative_xp_at(tier: u32, tier_xp: u64) -> u64 {
    let mut total = 0u64;
    for t in 2..=tier.min(EPILOGUE_MAX_TIER) {
        total += xp_to_complete_tier(t);
    }
    total.saturating_add(tier_xp)
}

/// Converts cumulative Act XP back into `(tier, xp_into_next_tier)`.
pub fn tier_from_cumulative_xp(total_xp: u64) -> (u32, u64) {
    let mut rem = total_xp;
    for next_tier in 2..=EPILOGUE_MAX_TIER {
        let req = xp_to_complete_tier(next_tier);
        if rem < req {
            return (next_tier - 1, rem);
        }
        rem -= req;
    }
    (EPILOGUE_MAX_TIER, 0)
}

impl BattlePassPlan {
    /// Validates numeric invariants before calculation.
    pub fn validate(&self) -> Result<(), BattlePassError> {
        if self.current_tier == 0 || self.current_tier > EPILOGUE_MAX_TIER {
            return Err(BattlePassError::InvalidCurrentTier(self.current_tier));
        }
        if self.target_tier == 0 || self.target_tier > EPILOGUE_MAX_TIER {
            return Err(BattlePassError::InvalidTargetTier(self.target_tier));
        }
        let next_req = xp_to_complete_tier(self.current_tier + 1);
        if next_req > 0 && self.current_tier_xp >= next_req {
            return Err(BattlePassError::InvalidTierXp {
                tier: self.current_tier,
                max: next_req,
                got: self.current_tier_xp,
            });
        }
        if self.days_remaining == 0 {
            return Err(BattlePassError::ZeroDaysRemaining(self.days_remaining));
        }
        if !(1.0..=30.0).contains(&self.avg_rounds_per_match)
            || !self.avg_rounds_per_match.is_finite()
        {
            return Err(BattlePassError::InvalidRounds(self.avg_rounds_per_match));
        }
        if !(1.0..=90.0).contains(&self.avg_match_minutes) || !self.avg_match_minutes.is_finite() {
            return Err(BattlePassError::InvalidMatchMinutes(self.avg_match_minutes));
        }
        if !(0.0..=100.0).contains(&self.win_rate_pct) || !self.win_rate_pct.is_finite() {
            return Err(BattlePassError::InvalidWinRate(self.win_rate_pct));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct XpSourceBreakdown {
    pub total_xp_needed: u64,
    pub today_daily_xp: u64,
    pub future_daily_xp: u64,
    pub backlog_weekly_xp: u64,
    pub future_weekly_xp: u64,
    pub event_bonus_xp: u64,
    pub total_mission_xp: u64,
    pub match_xp_needed: u64,
    pub surplus_xp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierMilestoneProjection {
    pub tier: u32,
    pub label: String,
    pub xp_needed_from_now: u64,
    pub match_xp_needed: u64,
    pub games_needed: u32,
    pub estimated_hours: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhatIfScenario {
    pub id: String,
    pub label: String,
    pub games_needed: u32,
    pub games_saved: i32,
    pub hours_needed: f32,
    pub hours_saved: f32,
    pub effective_xp_per_match: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BattlePassReport {
    pub pace_status: PaceStatus,
    pub xp: XpSourceBreakdown,
    pub next_tier_xp_cost: u64,
    pub match_xp_multiplier: f32,
    pub effective_xp_per_match: f32,
    pub games_needed_total: u32,
    pub games_per_day: f32,
    pub games_per_week: f32,
    pub estimated_hours_total: f32,
    pub estimated_minutes_per_day: f32,
    pub projected_final_tier: u32,
    pub projected_final_tier_xp: u64,
    pub milestones: Vec<TierMilestoneProjection>,
    pub scenarios: Vec<WhatIfScenario>,
}

/// Calculates games, playtime, XP ledger, milestones, and what-if scenarios for a Valorant Act Battle Pass.
pub fn calculate_battle_pass(plan: &BattlePassPlan) -> Result<BattlePassReport, BattlePassError> {
    plan.validate()?;

    let xp = compute_xp_breakdown(plan, plan.target_tier);
    let (match_xp_multiplier, effective_xp_per_match) = compute_match_xp(plan);
    let games_needed_total = games_for_xp(xp.match_xp_needed, effective_xp_per_match);

    let days_f = plan.days_remaining as f32;
    let games_per_day = (games_needed_total as f32) / days_f;
    let games_per_week = games_per_day * 7.0;
    let estimated_hours_total = ((games_needed_total as f32) * plan.avg_match_minutes) / 60.0;
    let estimated_minutes_per_day = games_per_day * plan.avg_match_minutes;

    let planned_total_games = (plan.planned_games_per_day.max(0.0) * days_f).round() as u64;
    let planned_match_xp =
        ((planned_total_games as f64) * f64::from(effective_xp_per_match)) as u64;
    let current_abs = cumulative_xp_at(plan.current_tier, plan.current_tier_xp);
    let projected_abs = current_abs
        .saturating_add(xp.total_mission_xp)
        .saturating_add(planned_match_xp);
    let (projected_final_tier, projected_final_tier_xp) = tier_from_cumulative_xp(projected_abs);

    let pace_status = if xp.total_xp_needed == 0 {
        PaceStatus::Complete
    } else if xp.match_xp_needed == 0 {
        PaceStatus::GuaranteedByMissions
    } else if plan.planned_games_per_day >= games_per_day * 1.10 {
        PaceStatus::OnPace
    } else if plan.planned_games_per_day >= games_per_day * 0.90 {
        PaceStatus::Tight
    } else {
        PaceStatus::Behind
    };

    let milestones = build_milestones(plan, xp.total_mission_xp, effective_xp_per_match);
    let scenarios = build_scenarios(plan, games_needed_total, estimated_hours_total);

    Ok(BattlePassReport {
        pace_status,
        xp,
        next_tier_xp_cost: xp_to_complete_tier(plan.current_tier + 1),
        match_xp_multiplier,
        effective_xp_per_match,
        games_needed_total,
        games_per_day,
        games_per_week,
        estimated_hours_total,
        estimated_minutes_per_day,
        projected_final_tier,
        projected_final_tier_xp,
        milestones,
        scenarios,
    })
}

fn compute_xp_breakdown(plan: &BattlePassPlan, target_tier: u32) -> XpSourceBreakdown {
    let current_abs = cumulative_xp_at(plan.current_tier, plan.current_tier_xp);
    let target_abs = cumulative_xp_at(target_tier, 0);
    let total_xp_needed = target_abs.saturating_sub(current_abs);

    let planned_daily = plan.planned_dailies_per_day.min(MAX_DAILY_CHECKPOINTS);
    let today_left = MAX_DAILY_CHECKPOINTS
        .saturating_sub(plan.dailies_done_today.min(MAX_DAILY_CHECKPOINTS))
        .min(planned_daily);
    let today_daily_xp = u64::from(today_left) * DAILY_CHECKPOINT_XP;

    let future_days = plan.days_remaining.saturating_sub(1);
    let future_daily_xp = u64::from(future_days) * u64::from(planned_daily) * DAILY_CHECKPOINT_XP;

    let backlog_weekly_xp =
        u64::from(plan.weekly_missions_backlog_left).saturating_mul(plan.avg_xp_per_weekly_mission);

    let per_future_week = plan.planned_missions_per_future_week.min(MISSIONS_PER_WEEK);
    let future_weekly_count = plan.future_weekly_resets.saturating_mul(per_future_week);
    let future_weekly_xp =
        u64::from(future_weekly_count).saturating_mul(plan.avg_xp_per_weekly_mission);

    let total_mission_xp = today_daily_xp
        .saturating_add(future_daily_xp)
        .saturating_add(backlog_weekly_xp)
        .saturating_add(future_weekly_xp)
        .saturating_add(plan.event_bonus_xp);

    let match_xp_needed = total_xp_needed.saturating_sub(total_mission_xp);
    let surplus_xp = total_mission_xp.saturating_sub(total_xp_needed);

    XpSourceBreakdown {
        total_xp_needed,
        today_daily_xp,
        future_daily_xp,
        backlog_weekly_xp,
        future_weekly_xp,
        event_bonus_xp: plan.event_bonus_xp,
        total_mission_xp,
        match_xp_needed,
        surplus_xp,
    }
}

fn squad_boost_bonus(squad_size: u32) -> f32 {
    match squad_size {
        0 | 1 => 0.0,
        2 => 0.08,
        3 => 0.12,
        4 => 0.16,
        _ => 0.20,
    }
}

fn compute_match_xp(plan: &BattlePassPlan) -> (f32, f32) {
    let mut bonus = squad_boost_bonus(plan.squad_size);
    if plan.premium_bp_boost {
        bonus += 0.03;
    }
    if plan.game_pass_boost {
        bonus += 0.20;
    }
    let mult = 1.0 + bonus;
    let raw = plan
        .mode_preset
        .raw_match_xp(plan.avg_rounds_per_match, plan.win_rate_pct);
    (mult, (raw * mult).max(1.0))
}

fn games_for_xp(match_xp_needed: u64, xp_per_match: f32) -> u32 {
    if match_xp_needed == 0 {
        return 0;
    }
    ((match_xp_needed as f64) / f64::from(xp_per_match)).ceil() as u32
}

fn build_milestones(
    plan: &BattlePassPlan,
    mission_xp: u64,
    xp_per_match: f32,
) -> Vec<TierMilestoneProjection> {
    let checkpoints: &[(u32, &str)] = &[
        (10, "Tier 10 (Chapter 2)"),
        (20, "Tier 20 (Chapter 4)"),
        (30, "Tier 30 (Chapter 6)"),
        (40, "Tier 40 (Chapter 8)"),
        (50, "Tier 50 (Main Pass Knife)"),
        (55, "Tier 55 (Full Epilogue)"),
    ];
    let mut targets: Vec<(u32, String)> = checkpoints
        .iter()
        .filter(|&&(tier, _)| tier > plan.current_tier)
        .map(|&(tier, label)| (tier, label.to_string()))
        .collect();

    if plan.target_tier > plan.current_tier && !targets.iter().any(|(t, _)| *t == plan.target_tier)
    {
        targets.push((
            plan.target_tier,
            format!("Tier {} (Target)", plan.target_tier),
        ));
        targets.sort_by_key(|(t, _)| *t);
    }

    let current_abs = cumulative_xp_at(plan.current_tier, plan.current_tier_xp);
    targets
        .into_iter()
        .map(|(tier, label)| {
            let needed = cumulative_xp_at(tier, 0).saturating_sub(current_abs);
            let match_xp = needed.saturating_sub(mission_xp);
            let games = games_for_xp(match_xp, xp_per_match);
            let hours = ((games as f32) * plan.avg_match_minutes) / 60.0;
            TierMilestoneProjection {
                tier,
                label,
                xp_needed_from_now: needed,
                match_xp_needed: match_xp,
                games_needed: games,
                estimated_hours: hours,
            }
        })
        .collect()
}

fn build_scenarios(
    plan: &BattlePassPlan,
    baseline_games: u32,
    baseline_hours: f32,
) -> Vec<WhatIfScenario> {
    let mut list = Vec::with_capacity(5);

    let mut stack5 = plan.clone();
    stack5.squad_size = 5;
    list.push(eval_scenario(
        "squad5",
        "5-Stack Squad Boost (+20% match XP)",
        &stack5,
        baseline_games,
        baseline_hours,
    ));

    let mut gp = plan.clone();
    gp.game_pass_boost = true;
    list.push(eval_scenario(
        "gamepass",
        "Xbox Game Pass Linked (+20% match XP)",
        &gp,
        baseline_games,
        baseline_hours,
    ));

    let mut full_dailies = plan.clone();
    full_dailies.planned_dailies_per_day = MAX_DAILY_CHECKPOINTS;
    list.push(eval_scenario(
        "dailies",
        "All 4/4 Daily Checkpoints every day",
        &full_dailies,
        baseline_games,
        baseline_hours,
    ));

    let mut swift = plan.clone();
    swift.mode_preset = ValModePreset::Swiftplay;
    swift.avg_rounds_per_match = ValModePreset::Swiftplay.default_rounds();
    swift.avg_match_minutes = ValModePreset::Swiftplay.default_minutes();
    list.push(eval_scenario(
        "swiftplay",
        "Switch grind queue to Swiftplay",
        &swift,
        baseline_games,
        baseline_hours,
    ));

    let mut spike = plan.clone();
    spike.mode_preset = ValModePreset::SpikeRush;
    spike.avg_rounds_per_match = ValModePreset::SpikeRush.default_rounds();
    spike.avg_match_minutes = ValModePreset::SpikeRush.default_minutes();
    list.push(eval_scenario(
        "spikerush",
        "Switch grind queue to Spike Rush",
        &spike,
        baseline_games,
        baseline_hours,
    ));

    list
}

fn eval_scenario(
    id: &str,
    label: &str,
    variant: &BattlePassPlan,
    baseline_games: u32,
    baseline_hours: f32,
) -> WhatIfScenario {
    let xp = compute_xp_breakdown(variant, variant.target_tier);
    let (_, xp_per_match) = compute_match_xp(variant);
    let games = games_for_xp(xp.match_xp_needed, xp_per_match);
    let hours = ((games as f32) * variant.avg_match_minutes) / 60.0;
    WhatIfScenario {
        id: id.to_string(),
        label: label.to_string(),
        games_needed: games,
        games_saved: (baseline_games as i32) - (games as i32),
        hours_needed: hours,
        hours_saved: baseline_hours - hours,
        effective_xp_per_match: xp_per_match,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_official_valorant_progressive_tier_xp_totals() {
        assert_eq!(xp_to_complete_tier(2), 2_000);
        assert_eq!(xp_to_complete_tier(3), 2_750);
        assert_eq!(xp_to_complete_tier(50), 38_000);
        assert_eq!(cumulative_xp_at(50, 0), 980_000);
        assert_eq!(cumulative_xp_at(55, 0), 1_162_500);
    }

    #[test]
    fn squad_boost_and_game_pass_stack_to_reduce_games_needed() {
        let mut plan = BattlePassPlan {
            current_tier: 10,
            target_tier: 50,
            days_remaining: 20,
            planned_dailies_per_day: 0,
            weekly_missions_backlog_left: 0,
            future_weekly_resets: 0,
            premium_bp_boost: false,
            squad_size: 1,
            game_pass_boost: false,
            ..Default::default()
        };
        let Ok(solo) = calculate_battle_pass(&plan) else {
            panic!("solo calc should succeed");
        };
        plan.premium_bp_boost = true;
        plan.squad_size = 5;
        plan.game_pass_boost = true;
        let Ok(boosted) = calculate_battle_pass(&plan) else {
            panic!("boosted calc should succeed");
        };
        assert!((boosted.match_xp_multiplier - 1.43).abs() < 0.001);
        assert!(boosted.games_needed_total < solo.games_needed_total);
    }
}
