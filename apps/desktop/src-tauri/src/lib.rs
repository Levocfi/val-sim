mod state;

use std::path::PathBuf;

use state::{AppError, AppState, BootstrapState};
use tauri::{AppHandle, Emitter, Manager, State};
use valsim_analytics::{
    AgentCompendiumEntry, CompendiumFilter, CounterSwapRecommendation, FullCompOptimizationResult,
    MatchupAnalysisRequest, MatchupAnalysisResult, MetaTournamentResult, SwapAdvisorRequest,
    TeamLoadoutOptimizationResult, TournamentCacheKey, analyze_matchup, optimize_full_comp,
    optimize_team_loadouts, recommend_counter_swaps, run_meta_tournament, search_agent_compendium,
};
use valsim_battlepass::{BattlePassPlan, BattlePassReport, calculate_battle_pass};
use valsim_cache::WorkspaceState;
use valsim_ingest::{SyncProgress, sync_official_dataset};
use valsim_sim::{BenchmarkResult, calibrate_all_buckets, run_throughput_benchmark};

fn to_ipc_err(err: AppError) -> String {
    err.to_string()
}

#[tauri::command]
fn get_bootstrap_state(state: State<'_, AppState>) -> Result<BootstrapState, String> {
    state.bootstrap().map_err(to_ipc_err)
}

#[tauri::command]
async fn sync_valorant_data(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<BootstrapState, String> {
    let app_for_progress = app.clone();
    let dataset = sync_official_dataset(move |progress: SyncProgress| {
        let _ = app_for_progress.emit("sync-progress", progress);
    })
    .await
    .map_err(|err| to_ipc_err(AppError::from(err)))?;

    let fingerprint = dataset
        .fingerprint()
        .map_err(|err| to_ipc_err(AppError::from(err)))?;

    let _ = app.emit(
        "sync-progress",
        SyncProgress {
            stage: "calibration".to_string(),
            completed: 0,
            total: 33,
            message: "Solving pick-rate-weighted equilibrium calibration across all 33 shards"
                .to_string(),
        },
    );

    let ds_clone = dataset.clone();
    let fp_clone = fingerprint.clone();
    let calibration =
        tokio::task::spawn_blocking(move || calibrate_all_buckets(&ds_clone, fp_clone))
            .await
            .map_err(|err| to_ipc_err(AppError::Join(err.to_string())))?;

    let _ = app.emit(
        "sync-progress",
        SyncProgress {
            stage: "complete".to_string(),
            completed: 33,
            total: 33,
            message: "Valorant data synced and calibrated".to_string(),
        },
    );

    state
        .apply_synced_data(dataset, fingerprint, calibration)
        .map_err(to_ipc_err)
}

#[tauri::command]
fn save_workspace(
    state: State<'_, AppState>,
    workspace: WorkspaceState,
) -> Result<BootstrapState, String> {
    state.update_workspace(workspace).map_err(to_ipc_err)
}

#[tauri::command]
async fn analyze_matchup_cmd(
    state: State<'_, AppState>,
    request: MatchupAnalysisRequest,
) -> Result<MatchupAnalysisResult, String> {
    let (dataset, engine, _) = state.snapshot_for_compute().map_err(to_ipc_err)?;
    tokio::task::spawn_blocking(move || analyze_matchup(&dataset, &engine, &request))
        .await
        .map_err(|err| to_ipc_err(AppError::Join(err.to_string())))?
        .map_err(|err| to_ipc_err(AppError::from(err)))
}

#[tauri::command]
async fn recommend_swaps_cmd(
    state: State<'_, AppState>,
    request: SwapAdvisorRequest,
) -> Result<Vec<CounterSwapRecommendation>, String> {
    let (dataset, engine, _) = state.snapshot_for_compute().map_err(to_ipc_err)?;
    tokio::task::spawn_blocking(move || recommend_counter_swaps(&dataset, &engine, &request))
        .await
        .map_err(|err| to_ipc_err(AppError::Join(err.to_string())))?
        .map_err(|err| to_ipc_err(AppError::from(err)))
}

#[tauri::command]
async fn optimize_comp_cmd(
    state: State<'_, AppState>,
    request: SwapAdvisorRequest,
) -> Result<FullCompOptimizationResult, String> {
    let (dataset, engine, _) = state.snapshot_for_compute().map_err(to_ipc_err)?;
    tokio::task::spawn_blocking(move || optimize_full_comp(&dataset, &engine, &request))
        .await
        .map_err(|err| to_ipc_err(AppError::Join(err.to_string())))?
        .map_err(|err| to_ipc_err(AppError::from(err)))
}

#[tauri::command]
async fn optimize_loadouts_cmd(
    state: State<'_, AppState>,
    request: MatchupAnalysisRequest,
) -> Result<TeamLoadoutOptimizationResult, String> {
    let (dataset, engine, _) = state.snapshot_for_compute().map_err(to_ipc_err)?;
    tokio::task::spawn_blocking(move || {
        optimize_team_loadouts(
            &dataset,
            &engine,
            &request.team_a,
            &request.team_b,
            &request.map_id,
            request.bucket,
            request.trials,
        )
    })
    .await
    .map_err(|err| to_ipc_err(AppError::Join(err.to_string())))?
    .map_err(|err| to_ipc_err(AppError::from(err)))
}

#[tauri::command]
fn search_compendium_cmd(
    state: State<'_, AppState>,
    filter: CompendiumFilter,
) -> Result<Vec<AgentCompendiumEntry>, String> {
    let (dataset, _, _) = state.snapshot_for_compute().map_err(to_ipc_err)?;
    Ok(search_agent_compendium(&dataset, &filter))
}

#[tauri::command]
async fn run_tournament_cmd(
    state: State<'_, AppState>,
    force_recompute: bool,
    trials_per_pair: Option<u32>,
) -> Result<MetaTournamentResult, String> {
    let (dataset, engine, workspace) = state.snapshot_for_compute().map_err(to_ipc_err)?;
    let key =
        TournamentCacheKey::build(&workspace.map_id, workspace.bucket(), &workspace.overrides)
            .key_string();

    if !force_recompute && let Some(cached) = state.cached_tournament(&key).map_err(to_ipc_err)? {
        return Ok(cached);
    }

    let trials = trials_per_pair.unwrap_or(6_000);
    let result = tokio::task::spawn_blocking(move || {
        run_meta_tournament(
            &dataset,
            &engine,
            &workspace.map_id,
            workspace.bucket(),
            &workspace.overrides,
            trials,
        )
    })
    .await
    .map_err(|err| to_ipc_err(AppError::Join(err.to_string())))?
    .map_err(|err| to_ipc_err(AppError::from(err)))?;

    state.store_tournament(result.clone()).map_err(to_ipc_err)?;
    Ok(result)
}

#[tauri::command]
async fn run_benchmark_cmd(
    state: State<'_, AppState>,
    trials: Option<u32>,
) -> Result<BenchmarkResult, String> {
    let (_, engine, workspace) = state.snapshot_for_compute().map_err(to_ipc_err)?;
    let count = trials.unwrap_or(500_000);
    tokio::task::spawn_blocking(move || {
        let team_a = engine.compile_team(&workspace.team_a)?;
        let team_b = engine.compile_team(&workspace.team_b)?;
        let map_idx = engine.map_idx(&workspace.map_id)?;
        run_throughput_benchmark(&engine, team_a, team_b, map_idx, workspace.bucket(), count)
    })
    .await
    .map_err(|err| to_ipc_err(AppError::Join(err.to_string())))?
    .map_err(|err| to_ipc_err(AppError::from(err)))
}

#[tauri::command]
fn export_snapshot_json(state: State<'_, AppState>) -> Result<String, String> {
    state.export_portable_json().map_err(to_ipc_err)
}

#[tauri::command]
fn import_snapshot_json(
    state: State<'_, AppState>,
    json_text: String,
) -> Result<BootstrapState, String> {
    state.import_portable_json(&json_text).map_err(to_ipc_err)
}

#[tauri::command]
fn calculate_battle_pass_cmd(plan: BattlePassPlan) -> Result<BattlePassReport, String> {
    calculate_battle_pass(&plan).map_err(|err| err.to_string())
}

/// Launches the VAL/SIM Tauri v2 desktop application.
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let builder = tauri::Builder::default()
        .setup(|app| {
            let cache_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            let cache_path = cache_dir.join("snapshot_cache.json");
            app.manage(AppState::load(cache_path));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            sync_valorant_data,
            save_workspace,
            analyze_matchup_cmd,
            recommend_swaps_cmd,
            optimize_comp_cmd,
            optimize_loadouts_cmd,
            search_compendium_cmd,
            run_tournament_cmd,
            run_benchmark_cmd,
            export_snapshot_json,
            import_snapshot_json,
            calculate_battle_pass_cmd,
        ]);

    if let Err(err) = builder.run(tauri::generate_context!()) {
        tracing::error!("VAL/SIM desktop exited with error: {err}");
    }
}
