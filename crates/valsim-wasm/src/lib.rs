use serde::Serialize;
use thiserror::Error;
use valsim_analytics::{
    CompendiumFilter, MatchupAnalysisRequest, SwapAdvisorRequest, TournamentCacheKey,
    analyze_matchup, optimize_full_comp, optimize_team_loadouts, recommend_counter_swaps,
    run_meta_tournament, search_agent_compendium,
};
use valsim_battlepass::{BattlePassPlan, calculate_battle_pass};
use valsim_cache::{PortableSnapshot, SnapshotCache, WorkspaceState};
use valsim_domain::{MetaComp, OfficialDataset, curated_meta_comps};
use valsim_sim::{CompiledEngine, run_throughput_benchmark};
use wasm_bindgen::prelude::*;

/// Represents runtime errors returned from the browser WASM engine.
#[derive(Debug, Error)]
pub enum WasmError {
    #[error("Valorant snapshot is not loaded yet")]
    NotSynced,
    #[error(transparent)]
    Cache(#[from] valsim_cache::CacheError),
    #[error(transparent)]
    Sim(#[from] valsim_sim::SimError),
    #[error(transparent)]
    Analytics(#[from] valsim_analytics::AnalyticsError),
    #[error(transparent)]
    BattlePass(#[from] valsim_battlepass::BattlePassError),
    #[error(transparent)]
    Domain(#[from] valsim_domain::DomainError),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Mirrors the Tauri bootstrap payload so desktop and static web share one TypeScript contract.
#[derive(Debug, Clone, Serialize)]
pub struct WasmBootstrapState {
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

/// Pure-Rust engine state shared between native tests and the `wasm-bindgen` wrapper.
#[derive(Default)]
pub struct WasmCore {
    cache: SnapshotCache,
    engine: Option<CompiledEngine>,
}

impl WasmCore {
    /// Creates an empty unsynced browser simulator core.
    pub fn new() -> Self {
        Self {
            cache: SnapshotCache::empty(),
            engine: None,
        }
    }

    /// Returns the serialized bootstrap state.
    pub fn get_bootstrap_json(&self) -> Result<String, WasmError> {
        Ok(serde_json::to_string(&self.build_bootstrap())?)
    }

    /// Restores full simulator state from a portable snapshot JSON bundle.
    pub fn import_snapshot_json(&mut self, json_text: &str) -> Result<String, WasmError> {
        let portable: PortableSnapshot = serde_json::from_str(json_text)?;
        self.cache.apply_portable_snapshot(portable)?;
        self.recompile();
        self.get_bootstrap_json()
    }

    /// Exports the active state as a self-contained portable JSON snapshot.
    pub fn export_snapshot_json(&self) -> Result<String, WasmError> {
        let portable = self.cache.to_portable_snapshot()?;
        Ok(serde_json::to_string_pretty(&portable)?)
    }

    /// Updates workspace controls and recompiles the engine if overrides changed.
    pub fn save_workspace_json(&mut self, workspace_json: &str) -> Result<String, WasmError> {
        let workspace: WorkspaceState = serde_json::from_str(workspace_json)?;
        workspace.overrides.validate()?;
        let overrides_changed = self.cache.workspace.overrides != workspace.overrides;
        self.cache.workspace = workspace;
        if let Some(dataset) = self.cache.dataset.clone() {
            self.cache.workspace.reconcile_with_dataset(&dataset);
        }
        if overrides_changed || self.engine.is_none() {
            self.recompile();
        }
        self.get_bootstrap_json()
    }

    /// Runs live 5v5 MR12 matchup analysis and returns serialized JSON.
    pub fn analyze_matchup_json(&self, request_json: &str) -> Result<String, WasmError> {
        let (dataset, engine) = self.require_ready()?;
        let req: MatchupAnalysisRequest = serde_json::from_str(request_json)?;
        let result = analyze_matchup(dataset, engine, &req)?;
        Ok(serde_json::to_string(&result)?)
    }

    /// Ranks single-agent counter-swaps and returns serialized JSON.
    pub fn recommend_swaps_json(&self, request_json: &str) -> Result<String, WasmError> {
        let (dataset, engine) = self.require_ready()?;
        let req: SwapAdvisorRequest = serde_json::from_str(request_json)?;
        let result = recommend_counter_swaps(dataset, engine, &req)?;
        Ok(serde_json::to_string(&result)?)
    }

    /// Runs coordinate-ascent Best Counter and Worst Trap comp optimization.
    pub fn optimize_comp_json(&self, request_json: &str) -> Result<String, WasmError> {
        let (dataset, engine) = self.require_ready()?;
        let req: SwapAdvisorRequest = serde_json::from_str(request_json)?;
        let result = optimize_full_comp(dataset, engine, &req)?;
        Ok(serde_json::to_string(&result)?)
    }

    /// Runs 20-build CRN Eco/Full-Buy loadout optimization.
    pub fn optimize_loadouts_json(&self, request_json: &str) -> Result<String, WasmError> {
        let (dataset, engine) = self.require_ready()?;
        let req: MatchupAnalysisRequest = serde_json::from_str(request_json)?;
        let result = optimize_team_loadouts(
            dataset,
            engine,
            &req.team_a,
            &req.team_b,
            &req.map_id,
            req.bucket,
            req.trials,
        )?;
        Ok(serde_json::to_string(&result)?)
    }

    /// Queries the 30-agent ability and tactical loadout compendium.
    pub fn search_compendium_json(&self, filter_json: &str) -> Result<String, WasmError> {
        let (dataset, _) = self.require_ready()?;
        let filter: CompendiumFilter = serde_json::from_str(filter_json)?;
        let result = search_agent_compendium(dataset, &filter);
        Ok(serde_json::to_string(&result)?)
    }

    /// Runs or retrieves the cached 12-comp round-robin meta tournament.
    pub fn run_tournament_json(
        &mut self,
        force_recompute: bool,
        trials_per_pair: u32,
    ) -> Result<String, WasmError> {
        let key = TournamentCacheKey::build(
            &self.cache.workspace.map_id,
            self.cache.workspace.bucket(),
            &self.cache.workspace.overrides,
        )
        .key_string();

        if !force_recompute && let Some(cached) = self.cache.tournaments.get(&key) {
            return Ok(serde_json::to_string(cached)?);
        }

        let (dataset, engine) = self.require_ready()?;
        let result = run_meta_tournament(
            dataset,
            engine,
            &self.cache.workspace.map_id,
            self.cache.workspace.bucket(),
            &self.cache.workspace.overrides,
            trials_per_pair,
        )?;
        let json = serde_json::to_string(&result)?;
        self.cache
            .tournaments
            .insert(result.cache_key.clone(), result);
        Ok(json)
    }

    /// Runs the built-in browser WASM throughput benchmark.
    pub fn run_benchmark_json(&self, trials: u32) -> Result<String, WasmError> {
        let (_, engine) = self.require_ready()?;
        let team_a = engine.compile_team(&self.cache.workspace.team_a)?;
        let team_b = engine.compile_team(&self.cache.workspace.team_b)?;
        let map_idx = engine.map_idx(&self.cache.workspace.map_id)?;
        let result = run_throughput_benchmark(
            engine,
            team_a,
            team_b,
            map_idx,
            self.cache.workspace.bucket(),
            trials,
        )?;
        Ok(serde_json::to_string(&result)?)
    }

    /// Calculates games, XP breakdown, milestones, and what-if scenarios for a Valorant Act Battle Pass.
    pub fn calculate_battle_pass_json(&self, plan_json: &str) -> Result<String, WasmError> {
        let plan: BattlePassPlan = serde_json::from_str(plan_json)?;
        let report = calculate_battle_pass(&plan)?;
        Ok(serde_json::to_string(&report)?)
    }

    fn require_ready(&self) -> Result<(&OfficialDataset, &CompiledEngine), WasmError> {
        let Some(dataset) = self.cache.dataset.as_ref() else {
            return Err(WasmError::NotSynced);
        };
        let Some(engine) = self.engine.as_ref() else {
            return Err(WasmError::NotSynced);
        };
        Ok((dataset, engine))
    }

    fn recompile(&mut self) {
        let Some(dataset) = self.cache.dataset.as_ref() else {
            self.engine = None;
            return;
        };
        let calibration = self.cache.calibration.clone().unwrap_or_default();
        self.engine =
            CompiledEngine::compile(dataset, &self.cache.workspace.overrides, calibration).ok();
    }

    fn build_bootstrap(&self) -> WasmBootstrapState {
        let (cal_count, cal_avg_mae) = match &self.cache.calibration {
            Some(cal) if !cal.buckets.is_empty() => {
                let sum: f32 = cal.buckets.values().map(|b| b.mae).sum();
                (cal.buckets.len(), sum / (cal.buckets.len() as f32))
            }
            _ => (0, 0.0),
        };

        WasmBootstrapState {
            synced: self.cache.dataset.is_some(),
            cache_path: "IndexedDB (browser local cache)".to_string(),
            dataset_fingerprint: self.cache.dataset_fingerprint.clone(),
            dataset: self.cache.dataset.clone(),
            calibration_bucket_count: cal_count,
            calibration_avg_mae: cal_avg_mae,
            cached_tournament_count: self.cache.tournaments.len(),
            meta_comps: curated_meta_comps(),
            workspace: self.cache.workspace.clone(),
        }
    }
}

/// Exposes the Rust VAL/SIM engine directly to browser Web Workers via `wasm-bindgen`.
#[wasm_bindgen]
pub struct ValSimWasm {
    core: WasmCore,
}

#[wasm_bindgen]
impl ValSimWasm {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            core: WasmCore::new(),
        }
    }

    pub fn get_bootstrap_state(&self) -> Result<String, JsValue> {
        self.core.get_bootstrap_json().map_err(to_js_err)
    }

    pub fn import_snapshot_json(&mut self, json_text: &str) -> Result<String, JsValue> {
        self.core.import_snapshot_json(json_text).map_err(to_js_err)
    }

    pub fn export_snapshot_json(&self) -> Result<String, JsValue> {
        self.core.export_snapshot_json().map_err(to_js_err)
    }

    pub fn save_workspace(&mut self, workspace_json: &str) -> Result<String, JsValue> {
        self.core
            .save_workspace_json(workspace_json)
            .map_err(to_js_err)
    }

    pub fn analyze_matchup(&self, request_json: &str) -> Result<String, JsValue> {
        self.core
            .analyze_matchup_json(request_json)
            .map_err(to_js_err)
    }

    pub fn recommend_swaps(&self, request_json: &str) -> Result<String, JsValue> {
        self.core
            .recommend_swaps_json(request_json)
            .map_err(to_js_err)
    }

    pub fn optimize_comp(&self, request_json: &str) -> Result<String, JsValue> {
        self.core
            .optimize_comp_json(request_json)
            .map_err(to_js_err)
    }

    pub fn optimize_loadouts(&self, request_json: &str) -> Result<String, JsValue> {
        self.core
            .optimize_loadouts_json(request_json)
            .map_err(to_js_err)
    }

    pub fn search_compendium(&self, filter_json: &str) -> Result<String, JsValue> {
        self.core
            .search_compendium_json(filter_json)
            .map_err(to_js_err)
    }

    pub fn run_tournament(
        &mut self,
        force_recompute: bool,
        trials_per_pair: u32,
    ) -> Result<String, JsValue> {
        self.core
            .run_tournament_json(force_recompute, trials_per_pair)
            .map_err(to_js_err)
    }

    pub fn run_benchmark(&self, trials: u32) -> Result<String, JsValue> {
        self.core.run_benchmark_json(trials).map_err(to_js_err)
    }

    pub fn calculate_battle_pass(&self, plan_json: &str) -> Result<String, JsValue> {
        self.core
            .calculate_battle_pass_json(plan_json)
            .map_err(to_js_err)
    }
}

impl Default for ValSimWasm {
    fn default() -> Self {
        Self::new()
    }
}

fn to_js_err(err: WasmError) -> JsValue {
    JsValue::from_str(&err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsynced_core_reports_not_synced_until_snapshot_loaded() {
        let core = WasmCore::new();
        let Ok(json) = core.get_bootstrap_json() else {
            panic!("bootstrap JSON should serialize");
        };
        assert!(json.contains("\"synced\":false"));
        assert!(core.run_benchmark_json(1000).is_err());
    }
}
