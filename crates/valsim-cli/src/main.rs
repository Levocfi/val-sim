use std::env;
use std::fs;
use std::path::PathBuf;

use thiserror::Error;
use valsim_cache::SnapshotCache;
use valsim_ingest::sync_official_dataset;
use valsim_sim::calibrate_all_buckets;

#[derive(Debug, Error)]
enum CliError {
    #[error("unknown command '{0}'; supported command: sync-snapshot [--out <path>]")]
    UnknownCommand(String),
    #[error("missing value for --out")]
    MissingOutPath,
    #[error(transparent)]
    Ingest(#[from] valsim_ingest::IngestError),
    #[error(transparent)]
    Domain(#[from] valsim_domain::DomainError),
    #[error(transparent)]
    Cache(#[from] valsim_cache::CacheError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("valsim-cli error: {err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), CliError> {
    let mut args = env::args().skip(1);
    let command = args.next().unwrap_or_else(|| "sync-snapshot".to_string());
    if command != "sync-snapshot" {
        return Err(CliError::UnknownCommand(command));
    }

    let mut out_path = PathBuf::from("apps/desktop/public/snapshot.json");
    while let Some(flag) = args.next() {
        if flag == "--out" {
            let value = args.next().ok_or(CliError::MissingOutPath)?;
            out_path = PathBuf::from(value);
        }
    }

    eprintln!("Syncing live Valorant agent, map, and version data from valorant-api.com...");
    let dataset = sync_official_dataset(|progress| {
        eprintln!(
            "[{}] {}/{} - {}",
            progress.stage, progress.completed, progress.total, progress.message
        );
    })
    .await?;

    let fingerprint = dataset.fingerprint()?;
    eprintln!(
        "Synced {} agents, {} maps, {} telemetry shards. Running equilibrium calibration...",
        dataset.agents.len(),
        dataset.maps.len(),
        dataset.telemetry.len()
    );

    let calibration = calibrate_all_buckets(&dataset, fingerprint.clone());
    let mut cache = SnapshotCache::empty();
    cache.dataset_fingerprint = Some(fingerprint);
    cache.workspace.reconcile_with_dataset(&dataset);
    cache.dataset = Some(dataset);
    cache.calibration = Some(calibration);

    let portable = cache.to_portable_snapshot()?;
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = out_path.with_extension("json.tmp");
    let json = serde_json::to_vec(&portable)?;
    fs::write(&tmp, json)?;
    fs::rename(&tmp, &out_path)?;

    eprintln!(
        "Wrote portable calibrated snapshot to {}",
        out_path.display()
    );
    Ok(())
}
