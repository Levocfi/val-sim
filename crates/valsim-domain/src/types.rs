use std::collections::{BTreeMap, HashSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::DomainError;

pub const ALL_REGIONS: [Region; 3] = [Region::Americas, Region::EMEA, Region::Pacific];

pub const ALL_TIERS: [RankTier; 10] = [
    RankTier::All,
    RankTier::Iron,
    RankTier::Bronze,
    RankTier::Silver,
    RankTier::Gold,
    RankTier::Platinum,
    RankTier::Diamond,
    RankTier::Ascendant,
    RankTier::Immortal,
    RankTier::Radiant,
];

pub const COMPETITIVE_RANKS: [RankTier; 9] = [
    RankTier::Iron,
    RankTier::Bronze,
    RankTier::Silver,
    RankTier::Gold,
    RankTier::Platinum,
    RankTier::Diamond,
    RankTier::Ascendant,
    RankTier::Immortal,
    RankTier::Radiant,
];

/// Represents one of the four Valorant tactical agent roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum Role {
    Duelist,
    Initiator,
    Controller,
    Sentinel,
}

impl Role {
    /// Parses a Riot role display name case-insensitively.
    pub fn from_riot_str(value: &str) -> Option<Self> {
        match value.trim().to_ascii_uppercase().as_str() {
            "DUELIST" => Some(Self::Duelist),
            "INITIATOR" => Some(Self::Initiator),
            "CONTROLLER" => Some(Self::Controller),
            "SENTINEL" => Some(Self::Sentinel),
            _ => None,
        }
    }
}

/// Represents Competitive or Unrated match queues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum Queue {
    Competitive,
    Unrated,
}

impl Queue {
    /// Returns the canonical queue key string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Competitive => "Competitive",
            Self::Unrated => "Unrated",
        }
    }
}

/// Represents a Valorant competitive region shard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Region {
    Americas,
    EMEA,
    Pacific,
}

impl Region {
    /// Returns the canonical region identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Americas => "Americas",
            Self::EMEA => "EMEA",
            Self::Pacific => "Pacific",
        }
    }
}

/// Represents all 9 Valorant competitive ranks plus the aggregate All bucket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum RankTier {
    All,
    Iron,
    Bronze,
    Silver,
    Gold,
    Platinum,
    Diamond,
    Ascendant,
    Immortal,
    Radiant,
}

impl RankTier {
    /// Returns the canonical tier identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Iron => "Iron",
            Self::Bronze => "Bronze",
            Self::Silver => "Silver",
            Self::Gold => "Gold",
            Self::Platinum => "Platinum",
            Self::Diamond => "Diamond",
            Self::Ascendant => "Ascendant",
            Self::Immortal => "Immortal",
            Self::Radiant => "Radiant",
        }
    }

    /// Returns a normalized mechanical and coordination skill factor from 0.0 (Iron) to 1.0 (Radiant).
    pub const fn skill_index(self) -> f32 {
        match self {
            Self::Iron => 0.0,
            Self::Bronze => 0.12,
            Self::Silver => 0.24,
            Self::Gold => 0.36,
            Self::All => 0.44,
            Self::Platinum => 0.48,
            Self::Diamond => 0.62,
            Self::Ascendant => 0.75,
            Self::Immortal => 0.88,
            Self::Radiant => 1.0,
        }
    }
}

/// Identifies a unique queue, region, and rank tier shard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TelemetryBucketKey {
    pub queue: Queue,
    pub region: Region,
    pub tier: RankTier,
}

impl TelemetryBucketKey {
    /// Normalizes Unrated buckets to All tier.
    pub const fn normalized(queue: Queue, region: Region, tier: RankTier) -> Self {
        let effective_tier = match queue {
            Queue::Competitive => tier,
            Queue::Unrated => RankTier::All,
        };
        Self {
            queue,
            region,
            tier: effective_tier,
        }
    }

    /// Formats a deterministic shard key string.
    pub fn key_string(self) -> String {
        format!(
            "{}:{}:{}",
            self.queue.as_str(),
            self.region.as_str(),
            self.tier.as_str()
        )
    }

    /// Enumerates all 33 Mode x Region x Tier telemetry buckets.
    pub fn all_official_buckets() -> Vec<Self> {
        let mut buckets = Vec::with_capacity(33);
        for region in ALL_REGIONS {
            for tier in ALL_TIERS {
                buckets.push(Self::normalized(Queue::Competitive, region, tier));
            }
            buckets.push(Self::normalized(Queue::Unrated, region, RankTier::All));
        }
        buckets
    }
}

impl fmt::Display for TelemetryBucketKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.key_string())
    }
}

/// Distinguishes 2-site and 3-site tactical map layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum MapSiteLayout {
    TwoSite,
    ThreeSite,
}

/// Compact tactical utility bitflags for zero-allocation round simulation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UtilityFlags(pub u32);

impl UtilityFlags {
    pub const NONE: Self = Self(0);
    pub const SMOKES: Self = Self(1 << 0);
    pub const FLASH: Self = Self(1 << 1);
    pub const RECON_INFO: Self = Self(1 << 2);
    pub const ENTRY_DASH: Self = Self(1 << 3);
    pub const FLANK_WATCH: Self = Self(1 << 4);
    pub const STALL_MOLLY: Self = Self(1 << 5);
    pub const ANTI_OP: Self = Self(1 << 6);
    pub const HEAL_RES: Self = Self(1 << 7);
    pub const SUPPRESS_EMP: Self = Self(1 << 8);
    pub const WALL_DENIAL: Self = Self(1 << 9);
    pub const POST_PLANT: Self = Self(1 << 10);
    pub const VULNERABLE: Self = Self(1 << 11);
    pub const MOVEMENT_TECH: Self = Self(1 << 12);
    pub const GLOBAL_UTIL: Self = Self(1 << 13);
    pub const OP_SYNERGY: Self = Self(1 << 14);
    pub const CLOSE_ANCHOR: Self = Self(1 << 15);

    #[inline]
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns human-readable labels for every active utility bit.
    pub fn labels(self) -> Vec<&'static str> {
        let pairs = [
            (Self::SMOKES, "Smokes"),
            (Self::FLASH, "Flash"),
            (Self::RECON_INFO, "Recon Info"),
            (Self::ENTRY_DASH, "Entry Space"),
            (Self::FLANK_WATCH, "Flank Watch"),
            (Self::STALL_MOLLY, "Stall / Molly"),
            (Self::ANTI_OP, "Anti-Op"),
            (Self::HEAL_RES, "Heal / Res"),
            (Self::SUPPRESS_EMP, "Suppress"),
            (Self::WALL_DENIAL, "Wall Denial"),
            (Self::POST_PLANT, "Post-Plant"),
            (Self::VULNERABLE, "Vulnerable"),
            (Self::MOVEMENT_TECH, "Movement"),
            (Self::GLOBAL_UTIL, "Global Util"),
            (Self::OP_SYNERGY, "Op Synergy"),
            (Self::CLOSE_ANCHOR, "Close Anchor"),
        ];
        pairs
            .into_iter()
            .filter_map(|(flag, label)| self.contains(flag).then_some(label))
            .collect()
    }
}

/// Holds numeric combat and utility metrics for a Valorant agent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AgentStats {
    pub entry_power: f32,
    pub first_blood: f32,
    pub anchor_power: f32,
    pub post_plant: f32,
    pub retake_power: f32,
    pub util_impact: f32,
    pub trade_clutch: f32,
    pub eco_resilience: f32,
    pub ult_orbs: f32,
    pub ult_impact: f32,
    pub base_power: f32,
    pub rank_scaling: f32,
    /// Tactical archetype vector `[Fast Execute, Default / Split, Site Control / Retake]`.
    pub archetype: [f32; 3],
}

/// Distinguishes Pistol/Eco loadout stance from Full-Buy weapon stance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum LoadoutStage {
    EcoPistol,
    FullBuy,
}

/// Stores numeric combat modifiers applied by an agent's chosen buy/loadout stance.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct LoadoutDelta {
    pub entry_power: f32,
    pub first_blood: f32,
    pub anchor_power: f32,
    pub post_plant: f32,
    pub retake_power: f32,
    pub util_impact: f32,
    pub eco_resilience: f32,
    pub trade_clutch: f32,
    pub skill_scaling: f32,
}

/// Stores tactical decision guidance for selecting an agent loadout stance.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadoutGuide {
    pub best_against: Vec<String>,
    pub best_with: Vec<String>,
    pub best_maps: Vec<String>,
    pub avoid_when: Vec<String>,
    pub decision_rule: String,
}

/// Represents one Eco/Pistol or Full-Buy tactical loadout option for an agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadoutOption {
    pub agent_id: String,
    pub stage: LoadoutStage,
    pub slot: u8,
    pub name: String,
    pub description: String,
    pub is_meta: bool,
    pub archetype: String,
    pub delta: LoadoutDelta,
    pub granted_flags: UtilityFlags,
    pub guide: LoadoutGuide,
}

/// Stores one official Riot Valorant agent ability from `valorant-api.com`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityInfo {
    pub slot: String,
    pub name: String,
    pub description: String,
    pub icon_url: String,
}

/// Represents one playable Valorant agent with abilities and 4 buy/loadout options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub description: String,
    pub portrait_url: String,
    pub role_icon_url: String,
    pub playstyle_tags: Vec<String>,
    pub stats: AgentStats,
    pub flags: UtilityFlags,
    pub abilities: Vec<AbilityInfo>,
    /// Ordered as `[eco_0, eco_1, buy_0, buy_1]`.
    pub loadouts: [LoadoutOption; 4],
}

impl Agent {
    /// Returns the default meta `[eco, full_buy]` loadout slots for this agent.
    pub fn default_meta_loadout(&self) -> AgentLoadoutSelection {
        let eco = if self.loadouts[1].is_meta && !self.loadouts[0].is_meta {
            1
        } else {
            0
        };
        let full_buy = if self.loadouts[3].is_meta && !self.loadouts[2].is_meta {
            1
        } else {
            0
        };
        AgentLoadoutSelection { eco, full_buy }
    }
}

/// Represents a directional agent counter or team synergy relationship.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairwiseRelation {
    pub source_id: String,
    pub target_id: String,
    pub score: f32,
    pub reason: String,
}

/// Stores official map metadata, side bias, and per-agent win rates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapInfo {
    pub id: String,
    pub name: String,
    pub layout: MapSiteLayout,
    pub splash_url: String,
    /// Attack side win bias centered at 0.0 (positive favors Attack, negative favors Defense).
    pub attack_bias: f32,
    /// Favorability vector `[Fast Execute, Default / Split, Site Control / Retake]`.
    pub archetype_favor: [f32; 3],
    pub agent_winrates: BTreeMap<String, f32>,
}

/// Stores win, pick, and ban-proxy rates for one agent in a shard.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AgentRateEntry {
    pub winrate: f32,
    pub pickrate: f32,
    pub banrate: f32,
}

/// Stores agent telemetry for one Queue x Region x Tier bucket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TelemetryTable {
    pub bucket: TelemetryBucketKey,
    pub entries: BTreeMap<String, AgentRateEntry>,
}

/// Contains the complete synced Valorant dataset used by VAL/SIM.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OfficialDataset {
    pub synced_at_utc: String,
    pub patch_version: String,
    pub branch: String,
    pub agents: Vec<Agent>,
    pub counters: Vec<PairwiseRelation>,
    pub synergies: Vec<PairwiseRelation>,
    pub maps: Vec<MapInfo>,
    pub telemetry: BTreeMap<String, TelemetryTable>,
}

impl OfficialDataset {
    /// Computes a deterministic SHA-256 fingerprint of the dataset.
    pub fn fingerprint(&self) -> Result<String, DomainError> {
        let mut hasher = Sha256::new();
        hasher.update(self.patch_version.as_bytes());
        hasher.update(serde_json::to_vec(&self.agents)?);
        hasher.update(serde_json::to_vec(&self.maps)?);
        hasher.update(serde_json::to_vec(&self.telemetry)?);
        let digest = hasher.finalize();
        let mut hex = String::with_capacity(64);
        for byte in digest {
            hex.push_str(&format!("{byte:02x}"));
        }
        Ok(hex)
    }

    /// Looks up an agent by ID.
    pub fn agent(&self, id: &str) -> Option<&Agent> {
        self.agents.iter().find(|a| a.id == id)
    }

    /// Looks up a map by ID.
    pub fn map(&self, id: &str) -> Option<&MapInfo> {
        self.maps.iter().find(|m| m.id == id)
    }

    /// Looks up telemetry with fallback to All tier in the same queue and region.
    pub fn telemetry_for(&self, bucket: TelemetryBucketKey) -> Option<&TelemetryTable> {
        let norm = TelemetryBucketKey::normalized(bucket.queue, bucket.region, bucket.tier);
        if let Some(table) = self.telemetry.get(&norm.key_string()) {
            return Some(table);
        }
        let fallback = TelemetryBucketKey::normalized(bucket.queue, bucket.region, RankTier::All);
        self.telemetry.get(&fallback.key_string())
    }

    /// Validates a 5-agent lineup for uniqueness and valid loadout slot bounds.
    pub fn validate_team(&self, roster: &TeamRoster) -> Result<(), DomainError> {
        let mut seen = HashSet::with_capacity(5);
        for (slot, agent_id) in roster.agents.iter().enumerate() {
            let agent = self
                .agent(agent_id)
                .ok_or_else(|| DomainError::UnknownAgent(agent_id.clone()))?;
            if !seen.insert(agent.id.as_str()) {
                return Err(DomainError::DuplicateAgentInTeam(agent.id.clone()));
            }
            let sel = roster.loadouts[slot];
            if sel.eco > 1 {
                return Err(DomainError::InvalidLoadoutSlot(sel.eco));
            }
            if sel.full_buy > 1 {
                return Err(DomainError::InvalidLoadoutSlot(sel.full_buy));
            }
        }
        Ok(())
    }
}

/// Identifies the equipped Eco/Pistol and Full-Buy loadout slots for one agent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AgentLoadoutSelection {
    pub eco: u8,
    pub full_buy: u8,
}

/// Represents a 5-agent Valorant lineup and equipped tactical loadouts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamRoster {
    pub agents: [String; 5],
    pub loadouts: [AgentLoadoutSelection; 5],
}

/// Holds non-destructive in-memory what-if balance overrides for one agent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct AgentOverride {
    pub entry_mult: Option<f32>,
    pub anchor_mult: Option<f32>,
    pub util_mult: Option<f32>,
    pub first_blood_mult: Option<f32>,
    pub ult_orbs: Option<f32>,
    pub base_power: Option<f32>,
}

impl AgentOverride {
    /// Validates every override field against allowed simulator bounds.
    pub fn validate(&self) -> Result<(), DomainError> {
        check_range("entry_mult", self.entry_mult, 0.60, 1.50)?;
        check_range("anchor_mult", self.anchor_mult, 0.60, 1.50)?;
        check_range("util_mult", self.util_mult, 0.60, 1.50)?;
        check_range("first_blood_mult", self.first_blood_mult, 0.60, 1.50)?;
        check_range("ult_orbs", self.ult_orbs, 5.0, 10.0)?;
        check_range("base_power", self.base_power, 0.80, 1.25)?;
        Ok(())
    }
}

fn check_range(
    field: &'static str,
    value: Option<f32>,
    min: f32,
    max: f32,
) -> Result<(), DomainError> {
    let Some(actual) = value else {
        return Ok(());
    };
    if !(min..=max).contains(&actual) || !actual.is_finite() {
        return Err(DomainError::OverrideOutOfRange {
            field,
            min,
            max,
            value: actual,
        });
    }
    Ok(())
}

/// Maps agent IDs to active what-if balance overrides.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OverrideSet {
    pub agents: BTreeMap<String, AgentOverride>,
}

impl OverrideSet {
    /// Validates every agent override in the set.
    pub fn validate(&self) -> Result<(), DomainError> {
        for cfg in self.agents.values() {
            cfg.validate()?;
        }
        Ok(())
    }

    /// Produces a deterministic hash string for tournament cache keying.
    pub fn cache_key(&self) -> String {
        if self.agents.is_empty() {
            return "none".to_string();
        }
        let mut hasher = Sha256::new();
        for (agent_id, cfg) in &self.agents {
            hasher.update(agent_id.as_bytes());
            for opt in [
                cfg.entry_mult,
                cfg.anchor_mult,
                cfg.util_mult,
                cfg.first_blood_mult,
                cfg.ult_orbs,
                cfg.base_power,
            ] {
                match opt {
                    Some(v) => {
                        hasher.update([1u8]);
                        hasher.update(v.to_bits().to_le_bytes());
                    }
                    None => hasher.update([0u8]),
                }
            }
        }
        let digest = hasher.finalize();
        let mut hex = String::with_capacity(16);
        for byte in &digest[..8] {
            hex.push_str(&format!("{byte:02x}"));
        }
        hex
    }
}

/// Represents one curated Valorant meta composition preset and tournament entrant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaComp {
    pub id: String,
    pub name: String,
    pub archetype: String,
    pub description: String,
    pub agents: [String; 5],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrated_bucket_normalizes_tier_to_all() {
        let key = TelemetryBucketKey::normalized(Queue::Unrated, Region::EMEA, RankTier::Radiant);
        assert_eq!(key.tier, RankTier::All);
        assert_eq!(key.key_string(), "Unrated:EMEA:All");
    }

    #[test]
    fn enumerates_all_thirty_three_telemetry_shards() {
        assert_eq!(TelemetryBucketKey::all_official_buckets().len(), 33);
    }

    #[test]
    fn override_validation_checks_bounds() {
        let bad = AgentOverride {
            ult_orbs: Some(12.0),
            ..Default::default()
        };
        assert!(bad.validate().is_err());

        let good = AgentOverride {
            entry_mult: Some(1.15),
            ult_orbs: Some(7.0),
            ..Default::default()
        };
        assert!(good.validate().is_ok());
    }
}
