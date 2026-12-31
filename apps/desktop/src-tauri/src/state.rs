use std::path::PathBuf;
use std::sync::RwLock;

use serde::Serialize;
use thiserror::Error;
use valsim_analytics::MetaTournamentResult;
use valsim_cache::{CacheError, PortableSnapshot, SnapshotCache, WorkspaceState};
use valsim_domain::{MetaComp, OfficialDataset, curated_meta_comps};
use valsim_sim::{CalibrationBundle, CompiledEngine, SimError};

/// Represents backend state and command failures.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Valorant dataset is not synced yet; run Live Sync or import a snapshot")]
    NotSynced,
    #[error("internal state lock was poisoned")]
    StatePoisoned,
    #[error(transparent)]
    Cache(#[from] CacheError),
    #[error(transparent)]
    Sim(#[from] SimError),
    #[error(transparent)]
    Analytics(#[from] valsim_analytics::AnalyticsError),
    #[error(transparent)]
    Ingest(#[from] valsim_ingest::IngestError),
    #[error(transparent)]
    Domain(#[from] valsim_domain::DomainError),
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("background task failed: {0}")]
    Join(String),
}

/// Summarizes simulator state returned to the React frontend on startup and after sync.
#[derive(Debug, Clone, Serialize)]
pub struct BootstrapState {
    pub synced: bool,
    pub cache_path: String,
    pub dataset_fingerprint: Option<String>,
    pub dataset: Option<OfficialDataset>,
    pub calibration_bucket_count: usize,
    pub calibration_avg_mae: f32,
    pub cached_tournament_count: usize,
    pub meta_comps: Vec<MetaComp>,
    pub workspace: WorkspaceState,
}

/// Holds loaded cache and compiled Monte Carlo engine inside Tauri managed state.
pub struct AppState {
    pub cache_path: PathBuf,
    inner: RwLock<RuntimeState>,
}

struct RuntimeState {
    cache: SnapshotCache,
    engine: Option<CompiledEngine>,
}

impl AppState {
    /// Loads `snapshot_cache.json` from `cache_path` and compiles the engine if synced.
    pub fn load(cache_path: PathBuf) -> Self {
        let cache = SnapshotCache::load_or_empty(&cache_path).unwrap_or_else(|err| {
            tracing::warn!("Failed to load snapshot cache at {:?}: {err}", cache_path);
            SnapshotCache::empty()
        });
        let engine = compile_from_cache(&cache);
        Self {
            cache_path,
            inner: RwLock::new(RuntimeState { cache, engine }),
        }
    }

    /// Returns a serializable snapshot of the current bootstrap state.
    pub fn bootstrap(&self) -> Result<BootstrapState, AppError> {
        let guard = self.inner.read().map_err(|_| AppError::StatePoisoned)?;
        Ok(build_bootstrap(&self.cache_path, &guard.cache))
    }

    /// Clones the loaded dataset, compiled engine, and workspace for lock-free simulation.
    pub fn snapshot_for_compute(
        &self,
    ) -> Result<(OfficialDataset, CompiledEngine, WorkspaceState), AppError> {
        let guard = self.inner.read().map_err(|_| AppError::StatePoisoned)?;
        let Some(dataset) = guard.cache.dataset.clone() else {
            return Err(AppError::NotSynced);
        };
        let Some(engine) = guard.engine.clone() else {
            return Err(AppError::NotSynced);
        };
        Ok((dataset, engine, guard.cache.workspace.clone()))
    }

    /// Persists an updated workspace and recompiles the engine if overrides changed.
    pub fn update_workspace(&self, workspace: WorkspaceState) -> Result<BootstrapState, AppError> {
        workspace.overrides.validate()?;
        let mut guard = self.inner.write().map_err(|_| AppError::StatePoisoned)?;
        let overrides_changed = guard.cache.workspace.overrides != workspace.overrides;
        guard.cache.workspace = workspace;
        if let Some(dataset) = guard.cache.dataset.clone() {
            guard.cache.workspace.reconcile_with_dataset(&dataset);
        }
        if overrides_changed || guard.engine.is_none() {
            guard.engine = compile_from_cache(&guard.cache);
        }
        guard.cache.save_atomic(&self.cache_path)?;
        Ok(build_bootstrap(&self.cache_path, &guard.cache))
    }

    /// Stores a freshly synced official dataset and equilibrium calibration to memory and disk.
    pub fn apply_synced_data(
        &self,
        dataset: OfficialDataset,
        fingerprint: String,
        calibration: CalibrationBundle,
    ) -> Result<BootstrapState, AppError> {
        let mut guard = self.inner.write().map_err(|_| AppError::StatePoisoned)?;
        let fingerprint_changed =
            guard.cache.dataset_fingerprint.as_deref() != Some(fingerprint.as_str());
        if fingerprint_changed {
            guard.cache.tournaments.clear();
        }
        guard.cache.dataset_fingerprint = Some(fingerprint);
        guard.cache.workspace.reconcile_with_dataset(&dataset);
        guard.cache.dataset = Some(dataset);
        guard.cache.calibration = Some(calibration);
        guard.engine = compile_from_cache(&guard.cache);
        guard.cache.save_atomic(&self.cache_path)?;
        Ok(build_bootstrap(&self.cache_path, &guard.cache))
    }

    /// Looks up a cached meta tournament by deterministic state key.
    pub fn cached_tournament(&self, key: &str) -> Result<Option<MetaTournamentResult>, AppError> {
        let guard = self.inner.read().map_err(|_| AppError::StatePoisoned)?;
        Ok(guard.cache.tournaments.get(key).cloned())
    }

    /// Stores a newly computed meta tournament in memory and persists it to disk.
    pub fn store_tournament(&self, result: MetaTournamentResult) -> Result<(), AppError> {
        let mut guard = self.inner.write().map_err(|_| AppError::StatePoisoned)?;
        guard
            .cache
            .tournaments
            .insert(result.cache_key.clone(), result);
        guard.cache.save_atomic(&self.cache_path)?;
        Ok(())
    }

    /// Exports the complete portable snapshot bundle as pretty-printed JSON.
    pub fn export_portable_json(&self) -> Result<String, AppError> {
        let guard = self.inner.read().map_err(|_| AppError::StatePoisoned)?;
        let portable = guard.cache.to_portable_snapshot()?;
        Ok(serde_json::to_string_pretty(&portable)?)
    }

    /// Imports a self-contained portable snapshot JSON bundle offline immediately.
    pub fn import_portable_json(&self, json_text: &str) -> Result<BootstrapState, AppError> {
        let portable: PortableSnapshot = serde_json::from_str(json_text)?;
        let mut guard = self.inner.write().map_err(|_| AppError::StatePoisoned)?;
        guard.cache.apply_portable_snapshot(portable)?;
        guard.engine = compile_from_cache(&guard.cache);
        guard.cache.save_atomic(&self.cache_path)?;
        Ok(build_bootstrap(&self.cache_path, &guard.cache))
    }
}

fn compile_from_cache(cache: &SnapshotCache) -> Option<CompiledEngine> {
    let dataset = cache.dataset.as_ref()?;
    let calibration = cache.calibration.clone().unwrap_or_default();
    CompiledEngine::compile(dataset, &cache.workspace.overrides, calibration).ok()
}

fn build_bootstrap(cache_path: &std::path::Path, cache: &SnapshotCache) -> BootstrapState {
    let (cal_count, cal_avg_mae) = match &cache.calibration {
        Some(cal) if !cal.buckets.is_empty() => {
            let sum: f32 = cal.buckets.values().map(|b| b.mae).sum();
            (cal.buckets.len(), sum / (cal.buckets.len() as f32))
        }
        _ => (0, 0.0),
    };

    BootstrapState {
        synced: cache.dataset.is_some(),
        cache_path: cache_path.to_string_lossy().to_string(),
        dataset_fingerprint: cache.dataset_fingerprint.clone(),
        dataset: cache.dataset.clone(),
        calibration_bucket_count: cal_count,
        calibration_avg_mae: cal_avg_mae,
        cached_tournament_count: cache.tournaments.len(),
        meta_comps: curated_meta_comps(),
        workspace: cache.workspace.clone(),
    }
}
