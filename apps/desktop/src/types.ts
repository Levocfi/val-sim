export type Role = "Duelist" | "Initiator" | "Controller" | "Sentinel";
export type Queue = "Competitive" | "Unrated";
export type Region = "Americas" | "EMEA" | "Pacific";
export type RankTier =
  | "All"
  | "Iron"
  | "Bronze"
  | "Silver"
  | "Gold"
  | "Platinum"
  | "Diamond"
  | "Ascendant"
  | "Immortal"
  | "Radiant";

export type LoadoutStage = "EcoPistol" | "FullBuy";
export type MapSiteLayout = "TwoSite" | "ThreeSite";

export interface TelemetryBucketKey {
  queue: Queue;
  region: Region;
  tier: RankTier;
}

export interface AgentStats {
  entry_power: number;
  first_blood: number;
  anchor_power: number;
  post_plant: number;
  retake_power: number;
  util_impact: number;
  trade_clutch: number;
  eco_resilience: number;
  ult_orbs: number;
  ult_impact: number;
  base_power: number;
  rank_scaling: number;
  archetype: [number, number, number];
}

export interface LoadoutDelta {
  entry_power: number;
  first_blood: number;
  anchor_power: number;
  post_plant: number;
  retake_power: number;
  util_impact: number;
  eco_resilience: number;
  trade_clutch: number;
  skill_scaling: number;
}

export interface LoadoutGuide {
  best_against: string[];
  best_with: string[];
  best_maps: string[];
  avoid_when: string[];
  decision_rule: string;
}

export interface LoadoutOption {
  agent_id: string;
  stage: LoadoutStage;
  slot: number;
  name: string;
  description: string;
  is_meta: boolean;
  archetype: string;
  delta: LoadoutDelta;
  granted_flags: number;
  guide: LoadoutGuide;
}

export interface AbilityInfo {
  slot: string;
  name: string;
  description: string;
  icon_url: string;
}

export interface Agent {
  id: string;
  name: string;
  role: Role;
  description: string;
  portrait_url: string;
  role_icon_url: string;
  playstyle_tags: string[];
  stats: AgentStats;
  flags: number;
  abilities: AbilityInfo[];
  loadouts: [LoadoutOption, LoadoutOption, LoadoutOption, LoadoutOption];
}

export interface MapInfo {
  id: string;
  name: string;
  layout: MapSiteLayout;
  splash_url: string;
  attack_bias: number;
  archetype_favor: [number, number, number];
  agent_winrates: Record<string, number>;
}

export interface OfficialDataset {
  synced_at_utc: string;
  patch_version: string;
  branch: string;
  agents: Agent[];
  maps: MapInfo[];
}

export interface AgentLoadoutSelection {
  eco: number;
  full_buy: number;
}

export interface TeamRoster {
  agents: [string, string, string, string, string];
  loadouts: [
    AgentLoadoutSelection,
    AgentLoadoutSelection,
    AgentLoadoutSelection,
    AgentLoadoutSelection,
    AgentLoadoutSelection,
  ];
}

export interface AgentOverride {
  entry_mult?: number | null;
  anchor_mult?: number | null;
  util_mult?: number | null;
  first_blood_mult?: number | null;
  ult_orbs?: number | null;
  base_power?: number | null;
}

export interface OverrideSet {
  agents: Record<string, AgentOverride>;
}

export interface MetaComp {
  id: string;
  name: string;
  archetype: string;
  description: string;
  agents: [string, string, string, string, string];
}

export type ValModePreset =
  | "Competitive"
  | "Unrated"
  | "Swiftplay"
  | "SpikeRush"
  | "TeamDeathmatch"
  | "Deathmatch";

export type PaceStatus =
  | "Complete"
  | "GuaranteedByMissions"
  | "OnPace"
  | "Tight"
  | "Behind";

export interface BattlePassPlan {
  current_tier: number;
  current_tier_xp: number;
  target_tier: number;
  days_remaining: number;
  dailies_done_today: number;
  planned_dailies_per_day: number;
  weekly_missions_backlog_left: number;
  future_weekly_resets: number;
  planned_missions_per_future_week: number;
  avg_xp_per_weekly_mission: number;
  event_bonus_xp: number;
  mode_preset: ValModePreset;
  avg_rounds_per_match: number;
  avg_match_minutes: number;
  win_rate_pct: number;
  premium_bp_boost: boolean;
  squad_size: number;
  game_pass_boost: boolean;
  planned_games_per_day: number;
}

export interface XpSourceBreakdown {
  total_xp_needed: number;
  today_daily_xp: number;
  future_daily_xp: number;
  backlog_weekly_xp: number;
  future_weekly_xp: number;
  event_bonus_xp: number;
  total_mission_xp: number;
  match_xp_needed: number;
  surplus_xp: number;
}

export interface TierMilestoneProjection {
  tier: number;
  label: string;
  xp_needed_from_now: number;
  match_xp_needed: number;
  games_needed: number;
  estimated_hours: number;
}

export interface WhatIfScenario {
  id: string;
  label: string;
  games_needed: number;
  games_saved: number;
  hours_needed: number;
  hours_saved: number;
  effective_xp_per_match: number;
}

export interface BattlePassReport {
  pace_status: PaceStatus;
  xp: XpSourceBreakdown;
  next_tier_xp_cost: number;
  match_xp_multiplier: number;
  effective_xp_per_match: number;
  games_needed_total: number;
  games_per_day: number;
  games_per_week: number;
  estimated_hours_total: number;
  estimated_minutes_per_day: number;
  projected_final_tier: number;
  projected_final_tier_xp: number;
  milestones: TierMilestoneProjection[];
  scenarios: WhatIfScenario[];
}

export const DEFAULT_BATTLE_PASS_PLAN: BattlePassPlan = {
  current_tier: 1,
  current_tier_xp: 0,
  target_tier: 50,
  days_remaining: 45,
  dailies_done_today: 0,
  planned_dailies_per_day: 4,
  weekly_missions_backlog_left: 3,
  future_weekly_resets: 6,
  planned_missions_per_future_week: 3,
  avg_xp_per_weekly_mission: 18000,
  event_bonus_xp: 0,
  mode_preset: "Competitive",
  avg_rounds_per_match: 21,
  avg_match_minutes: 36,
  win_rate_pct: 50,
  premium_bp_boost: true,
  squad_size: 1,
  game_pass_boost: false,
  planned_games_per_day: 2,
};

export interface WorkspaceState {
  queue: Queue;
  region: Region;
  tier: RankTier;
  map_id: string;
  trials: number;
  team_a: TeamRoster;
  team_b: TeamRoster;
  locked_slots: [boolean, boolean, boolean, boolean, boolean];
  banned_agents: string[];
  auto_ban_top_4: boolean;
  overrides: OverrideSet;
  theme: "dark" | "light";
  battle_pass?: BattlePassPlan;
}

export interface BootstrapState {
  synced: boolean;
  cache_path: string;
  dataset_fingerprint: string | null;
  dataset: OfficialDataset | null;
  calibration_bucket_count: number;
  calibration_avg_mae: number;
  cached_tournament_count: number;
  meta_comps: MetaComp[];
  workspace: WorkspaceState;
}

export interface SyncProgress {
  stage: string;
  completed: number;
  total: number;
  message: string;
}

export interface SimulationTelemetry {
  win_rate_a: number;
  ci_low: number;
  ci_high: number;
  round_win_rate_a: number;
  attack_win_rate_a: number;
  defense_win_rate_a: number;
  pistol_win_rate_a: number;
  first_blood_rate_a: number;
  first_blood_rate_b: number;
  post_plant_win_rate_a: number;
  avg_ults_a: number;
  avg_ults_b: number;
  calibration_mae: number;
  trials: number;
  elapsed_ms: number;
  matches_per_sec: number;
}

export interface AttributionBreakdown {
  agent_counters: number;
  team_synergy: number;
  map_fit: number;
  tactical_rps: number;
  loadout_edge: number;
  utility_coverage: number;
  economy_pistol: number;
  firepower_clutch: number;
}

export interface TeamUtilityProfile {
  label: string;
  execute_pct: number;
  default_pct: number;
  control_pct: number;
  entry_rating: number;
  anchor_rating: number;
  util_rating: number;
  missing_utility: string[];
}

export interface AgentImpactScore {
  agent_id: string;
  agent_name: string;
  slot: number;
  net_score: number;
  counter_notes: string[];
  synergy_notes: string[];
}

export interface CrossRankPoint {
  tier: RankTier;
  win_rate_a: number;
  ci_low: number;
  ci_high: number;
}

export interface MatchupAnalysisResult {
  telemetry: SimulationTelemetry;
  verdict: "Favored" | "Even" | "Countered";
  attribution: AttributionBreakdown;
  profile_a: TeamUtilityProfile;
  profile_b: TeamUtilityProfile;
  impact_a: AgentImpactScore[];
  impact_b: AgentImpactScore[];
  cross_rank_curve: CrossRankPoint[];
}

export interface CounterSwapRecommendation {
  slot: number;
  role: Role;
  from_agent_id: string;
  from_agent_name: string;
  to_agent_id: string;
  to_agent_name: string;
  projected_win_rate: number;
  delta_win_rate: number;
  live_win_rate: number;
  live_pick_rate: number;
  live_ban_rate: number;
  ban_warning: string | null;
  primary_reason: string;
  secondary_reason: string;
  default_loadout: AgentLoadoutSelection;
}

export interface CompCandidateResult {
  roster: TeamRoster;
  win_rate_a: number;
  delta_vs_current: number;
  archetype_label: string;
  highlights: string[];
}

export interface FullCompOptimizationResult {
  baseline_win_rate: number;
  effective_bans: string[];
  best_counter: CompCandidateResult;
  worst_trap: CompCandidateResult;
}

export interface LoadoutBuildScore {
  selection: AgentLoadoutSelection;
  eco_name: string;
  full_buy_name: string;
  win_rate_a: number;
  delta_vs_current: number;
  is_meta_default: boolean;
}

export interface AgentLoadoutOptimization {
  slot: number;
  agent_id: string;
  agent_name: string;
  current: AgentLoadoutSelection;
  optimal: AgentLoadoutSelection;
  optimal_eco_name: string;
  optimal_buy_name: string;
  eco_delta_wr: number;
  buy_delta_wr: number;
  is_counter_build: boolean;
  phase_note: string;
  justification_bullets: string[];
  switch_triggers: string[];
  ranked_builds: LoadoutBuildScore[];
}

export interface TeamLoadoutOptimizationResult {
  current_win_rate: number;
  optimal_win_rate: number;
  total_loadout_swing: number;
  deviations_from_meta: number;
  elapsed_ms: number;
  optimal_loadouts: [
    AgentLoadoutSelection,
    AgentLoadoutSelection,
    AgentLoadoutSelection,
    AgentLoadoutSelection,
    AgentLoadoutSelection,
  ];
  agents: AgentLoadoutOptimization[];
}

export interface AgentCompendiumEntry {
  agent_id: string;
  agent_name: string;
  role: Role;
  description: string;
  portrait_url: string;
  playstyle_tags: string[];
  abilities: AbilityInfo[];
  loadouts: LoadoutOption[];
}

export interface TournamentStanding {
  rank: number;
  comp: MetaComp;
  avg_win_rate: number;
  best_matchup_name: string;
  best_matchup_wr: number;
  worst_matchup_name: string;
  worst_matchup_wr: number;
}

export interface MetaTournamentResult {
  cache_key: string;
  total_matches_simulated: number;
  elapsed_ms: number;
  standings: TournamentStanding[];
  matrix: number[][];
}

export interface BenchmarkResult {
  trials: number;
  elapsed_ms: number;
  matches_per_sec: number;
  threads: number;
  sample_win_rate: number;
}

export const ALL_REGIONS: Region[] = ["Americas", "EMEA", "Pacific"];

export const ALL_TIERS: RankTier[] = [
  "All",
  "Iron",
  "Bronze",
  "Silver",
  "Gold",
  "Platinum",
  "Diamond",
  "Ascendant",
  "Immortal",
  "Radiant",
];

export const ALL_ROLES: Role[] = ["Duelist", "Initiator", "Controller", "Sentinel"];

const UTILITY_FLAG_LABELS: [number, string][] = [
  [1 << 0, "Smokes"],
  [1 << 1, "Flash"],
  [1 << 2, "Recon Info"],
  [1 << 3, "Entry Space"],
  [1 << 4, "Flank Watch"],
  [1 << 5, "Stall / Molly"],
  [1 << 6, "Anti-Op"],
  [1 << 7, "Heal / Res"],
  [1 << 8, "Suppress"],
  [1 << 9, "Wall Denial"],
  [1 << 10, "Post-Plant"],
  [1 << 11, "Vulnerable"],
  [1 << 12, "Movement"],
  [1 << 13, "Global Util"],
  [1 << 14, "Op Synergy"],
  [1 << 15, "Close Anchor"],
];

export function decodeFlagLabels(bits: number): string[] {
  return UTILITY_FLAG_LABELS.filter(([bit]) => (bits & bit) === bit).map(([, label]) => label);
}

export function defaultMetaLoadout(agent: Agent): AgentLoadoutSelection {
  const eco = agent.loadouts[1]?.is_meta && !agent.loadouts[0]?.is_meta ? 1 : 0;
  const full_buy = agent.loadouts[3]?.is_meta && !agent.loadouts[2]?.is_meta ? 1 : 0;
  return { eco, full_buy };
}

export function fmtPct(value: number, digits = 2): string {
  return `${(value * 100).toFixed(digits)}%`;
}

export function fmtDelta(value: number): string {
  const pct = value * 100;
  const sign = pct >= 0 ? "+" : "";
  return `${sign}${pct.toFixed(2)}%`;
}
