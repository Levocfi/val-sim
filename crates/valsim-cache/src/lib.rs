use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use valsim_analytics::MetaTournamentResult;
use valsim_battlepass::BattlePassPlan;
use valsim_domain::{
    AgentLoadoutSelection, OfficialDataset, OverrideSet, Queue, RankTier, Region, TeamRoster,
    TelemetryBucketKey,
};
use valsim_sim::CalibrationBundle;

pub const SNAPSHOT_FORMAT_VERSION: u32 = 1;

/// Represents disk cache and portable snapshot I/O errors.
#[derive(Debug, Error)]
pub enum CacheError {
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("domain validation error: {0}")]
    Domain(#[from] valsim_domain::DomainError),
    #[error("cannot export portable snapshot before syncing Valorant data")]
    DatasetMissing,
    #[error("unsupported snapshot format version {0}")]
    UnsupportedVersion(u32),
}

/// Persists active simulator controls, teams, loadouts, locks, bans, overrides, and Battle Pass plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceState {
    pub queue: Queue,
    pub region: Region,
    pub tier: RankTier,
    pub map_id: String,
    pub trials: u32,
    pub team_a: TeamRoster,
    pub team_b: TeamRoster,
    pub locked_slots: [bool; 5],
    pub banned_agents: Vec<String>,
    pub auto_ban_top_4: bool,
    pub overrides: OverrideSet,
    pub theme: String,
    #[serde(default)]
    pub battle_pass: BattlePassPlan,
}

impl Default for WorkspaceState {
    fn default() -> Self {
        Self {
            queue: Queue::Competitive,
            region: Region::Americas,
            tier: RankTier::All,
            map_id: "ascent".to_string(),
            trials: 60_000,
            team_a: TeamRoster {
                agents: [
                    "jett".to_string(),
                    "sova".to_string(),
                    "kayo".to_string(),
                    "omen".to_string(),
                    "killjoy".to_string(),
                ],
                loadouts: [AgentLoadoutSelection::default(); 5],
            },
            team_b: TeamRoster {
                agents: [
                    "raze".to_string(),
                    "fade".to_string(),
                    "breach".to_string(),
                    "clove".to_string(),
                    "cypher".to_string(),
                ],
                loadouts: [AgentLoadoutSelection::default(); 5],
            },
            locked_slots: [false; 5],
            banned_agents: Vec::new(),
            auto_ban_top_4: false,
            overrides: OverrideSet::default(),
            theme: "dark".to_string(),
            battle_pass: BattlePassPlan::default(),
        }
    }
}

impl WorkspaceState {
    /// Returns the normalized active telemetry bucket.
    pub const fn bucket(&self) -> TelemetryBucketKey {
        TelemetryBucketKey::normalized(self.queue, self.region, self.tier)
    }

    /// Reconciles rosters and map selection against a freshly synced dataset.
    pub fn reconcile_with_dataset(&mut self, dataset: &OfficialDataset) {
        if dataset.map(&self.map_id).is_none()
            && let Some(first_map) = dataset.maps.first()
        {
            self.map_id = first_map.id.clone();
        }
        reconcile_team(&mut self.team_a, dataset, 0);
        reconcile_team(&mut self.team_b, dataset, 5);
    }
}

fn reconcile_team(team: &mut TeamRoster, dataset: &OfficialDataset, offset: usize) {
    if dataset.validate_team(team).is_ok() {
        return;
    }
    if dataset.agents.len() < 5 {
        return;
    }
    let total = dataset.agents.len();
    for slot in 0..5 {
        let agent = &dataset.agents[(offset + slot) % total];
        team.agents[slot] = agent.id.clone();
        team.loadouts[slot] = agent.default_meta_loadout();
    }
}

/// Stores the persistent local startup cache (`snapshot_cache.json`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SnapshotCache {
    pub version: u32,
    pub dataset_fingerprint: Option<String>,
    pub dataset: Option<OfficialDataset>,
    pub calibration: Option<CalibrationBundle>,
    pub tournaments: BTreeMap<String, MetaTournamentResult>,
    pub workspace: WorkspaceState,
}

impl SnapshotCache {
    /// Creates an empty unsynced cache with default workspace settings.
    pub fn empty() -> Self {
        Self {
            version: SNAPSHOT_FORMAT_VERSION,
            dataset_fingerprint: None,
            dataset: None,
            calibration: None,
            tournaments: BTreeMap::new(),
            workspace: WorkspaceState::default(),
        }
    }

    /// Loads `snapshot_cache.json` from disk or returns an empty cache if absent.
    pub fn load_or_empty(path: &Path) -> Result<Self, CacheError> {
        if !path.exists() {
            return Ok(Self::empty());
        }
        let raw = fs::read_to_string(path)?;
        let mut parsed: Self = serde_json::from_str(&raw)?;
        if parsed.version == 0 {
            parsed.version = SNAPSHOT_FORMAT_VERSION;
        }
        if let (Some(dataset), Some(cal)) = (&parsed.dataset, &mut parsed.calibration) {
            let agent_ids: Vec<String> = dataset.agents.iter().map(|a| a.id.clone()).collect();
            cal.compile_flat(&agent_ids);
        }
        Ok(parsed)
    }

    /// Atomically persists the cache to disk via a temporary sibling file.
    pub fn save_atomic(&self, path: &Path) -> Result<(), CacheError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let serialized = serde_json::to_vec_pretty(self)?;
        fs::write(&tmp, serialized)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Builds a self-contained portable snapshot bundle for offline export.
    pub fn to_portable_snapshot(&self) -> Result<PortableSnapshot, CacheError> {
        let Some(dataset) = self.dataset.clone() else {
            return Err(CacheError::DatasetMissing);
        };
        let fingerprint = match &self.dataset_fingerprint {
            Some(fp) => fp.clone(),
            None => dataset.fingerprint()?,
        };
        let calibration = self.calibration.clone().unwrap_or_default();
        Ok(PortableSnapshot {
            version: SNAPSHOT_FORMAT_VERSION,
            exported_at_utc: Utc::now().to_rfc3339(),
            dataset_fingerprint: fingerprint,
            dataset,
            calibration,
            tournaments: self.tournaments.clone(),
            workspace: self.workspace.clone(),
        })
    }

    /// Restores full simulator state offline from a portable snapshot bundle.
    pub fn apply_portable_snapshot(
        &mut self,
        mut snapshot: PortableSnapshot,
    ) -> Result<(), CacheError> {
        if snapshot.version != SNAPSHOT_FORMAT_VERSION {
            return Err(CacheError::UnsupportedVersion(snapshot.version));
        }
        let agent_ids: Vec<String> = snapshot
            .dataset
            .agents
            .iter()
            .map(|a| a.id.clone())
            .collect();
        snapshot.calibration.compile_flat(&agent_ids);
        snapshot.workspace.reconcile_with_dataset(&snapshot.dataset);

        self.version = SNAPSHOT_FORMAT_VERSION;
        self.dataset_fingerprint = Some(snapshot.dataset_fingerprint);
        self.dataset = Some(snapshot.dataset);
        self.calibration = Some(snapshot.calibration);
        self.tournaments = snapshot.tournaments;
        self.workspace = snapshot.workspace;
        Ok(())
    }
}

/// Represents a self-contained portable `.json` snapshot for instant offline restore.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortableSnapshot {
    pub version: u32,
    pub exported_at_utc: String,
    pub dataset_fingerprint: String,
    pub dataset: OfficialDataset,
    pub calibration: CalibrationBundle,
    pub tournaments: BTreeMap<String, MetaTournamentResult>,
    pub workspace: WorkspaceState,
}

#[cfg(test)]
mod tests {
    use super::*;
    use valsim_domain::{
        Agent, MapInfo, Role, build_agent_loadouts, default_agent_profile, map_tactical_spec,
    };

    fn minimal_dataset() -> OfficialDataset {
        let specs = [
            ("jett", "Jett", Role::Duelist),
            ("sova", "Sova", Role::Initiator),
            ("kayo", "KAY/O", Role::Initiator),
            ("omen", "Omen", Role::Controller),
            ("killjoy", "Killjoy", Role::Sentinel),
            ("raze", "Raze", Role::Duelist),
            ("fade", "Fade", Role::Initiator),
            ("breach", "Breach", Role::Initiator),
            ("clove", "Clove", Role::Controller),
            ("cypher", "Cypher", Role::Sentinel),
        ];
        let agents = specs
            .into_iter()
            .map(|(id, name, role)| {
                let profile = default_agent_profile(id, role);
                let loadouts = build_agent_loadouts(id, name, role, profile.flags);
                Agent {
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
                }
            })
            .collect();

        let map_spec = map_tactical_spec("ascent", "A/B Sites");
        OfficialDataset {
            synced_at_utc: "2026-12-30T00:00:00Z".to_string(),
            patch_version: "13.11".to_string(),
            branch: "release-13.11".to_string(),
            agents,
            counters: Vec::new(),
            synergies: Vec::new(),
            maps: vec![MapInfo {
                id: "ascent".to_string(),
                name: "Ascent".to_string(),
                layout: map_spec.layout,
                splash_url: String::new(),
                attack_bias: map_spec.attack_bias,
                archetype_favor: map_spec.archetype_favor,
                agent_winrates: BTreeMap::new(),
            }],
            telemetry: BTreeMap::new(),
        }
    }

    #[test]
    fn disk_cache_and_portable_snapshot_round_trip_cleanly() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir should succeed");
        };
        let path = dir.path().join("snapshot_cache.json");

        let mut cache = SnapshotCache::empty();
        let ds = minimal_dataset();
        let Ok(fp) = ds.fingerprint() else {
            panic!("fingerprint should succeed");
        };
        cache.dataset_fingerprint = Some(fp.clone());
        cache.dataset = Some(ds);
        let mut cal = CalibrationBundle::default();
        cal.dataset_fingerprint = fp.clone();
        cache.calibration = Some(cal);
        cache.workspace.trials = 120_000;

        assert!(cache.save_atomic(&path).is_ok());
        let Ok(reloaded) = SnapshotCache::load_or_empty(&path) else {
            panic!("reload should succeed");
        };
        assert_eq!(reloaded.dataset_fingerprint.as_deref(), Some(fp.as_str()));
        assert_eq!(reloaded.workspace.trials, 120_000);

        let Ok(portable) = reloaded.to_portable_snapshot() else {
            panic!("portable export should succeed");
        };
        let mut target = SnapshotCache::empty();
        assert!(target.apply_portable_snapshot(portable).is_ok());
        assert_eq!(target.workspace.trials, 120_000);
        assert!(target.dataset.is_some());
    }
}
