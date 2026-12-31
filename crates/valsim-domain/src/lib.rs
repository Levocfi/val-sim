pub mod error;
pub mod profiles;
pub mod types;

pub use error::DomainError;
pub use profiles::{
    MapTacticalSpec, build_agent_loadouts, curated_meta_comps, default_agent_profile,
    map_tactical_spec, synthesize_counter_matrix, synthesize_synergy_matrix,
};
pub use types::{
    ALL_REGIONS, ALL_TIERS, AbilityInfo, Agent, AgentLoadoutSelection, AgentOverride,
    AgentRateEntry, AgentStats, COMPETITIVE_RANKS, LoadoutDelta, LoadoutGuide, LoadoutOption,
    LoadoutStage, MapInfo, MapSiteLayout, MetaComp, OfficialDataset, OverrideSet, PairwiseRelation,
    Queue, RankTier, Region, Role, TeamRoster, TelemetryBucketKey, TelemetryTable, UtilityFlags,
};
