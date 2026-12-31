use std::collections::BTreeMap;
use std::time::Duration;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use valsim_domain::{
    AbilityInfo, Agent, AgentRateEntry, MapInfo, OfficialDataset, Queue, RankTier, Region, Role,
    TelemetryBucketKey, TelemetryTable, build_agent_loadouts, default_agent_profile,
    map_tactical_spec, synthesize_counter_matrix, synthesize_synergy_matrix,
};

const VALORANT_API: &str = "https://valorant-api.com/v1";
const USER_AGENT: &str = "VAL-SIM/0.1 (valorant-data-sync)";

/// Reports live progress during a Valorant data sync.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncProgress {
    pub stage: String,
    pub completed: usize,
    pub total: usize,
    pub message: String,
}

/// Represents errors encountered while syncing Valorant game data.
#[derive(Debug, Error)]
pub enum IngestError {
    #[error("HTTP request to {url} failed: {source}")]
    Http {
        url: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("API returned HTTP status {status} for {url}")]
    UnexpectedStatus { url: String, status: u16 },
    #[error("failed to parse JSON from {url}: {source}")]
    JsonParse {
        url: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("playable agent list was empty")]
    EmptyRoster,
    #[error("failed to build HTTP client: {0}")]
    ClientBuild(#[from] reqwest::Error),
}

#[derive(Debug, Deserialize)]
struct ApiEnvelope<T> {
    data: T,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VersionData {
    #[serde(default)]
    riot_client_version: String,
    #[serde(default)]
    branch: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAgent {
    display_name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    display_icon: Option<String>,
    role: Option<RawRole>,
    #[serde(default)]
    abilities: Vec<RawAbility>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRole {
    display_name: String,
    #[serde(default)]
    display_icon: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAbility {
    slot: String,
    display_name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    display_icon: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMap {
    display_name: String,
    #[serde(default)]
    tactical_description: Option<String>,
    #[serde(default)]
    splash: Option<String>,
}

/// Fetches live version, playable agents with abilities, and standard tactical maps from `valorant-api.com`.
pub async fn sync_official_dataset<F>(on_progress: F) -> Result<OfficialDataset, IngestError>
where
    F: Fn(SyncProgress) + Send + Sync + 'static,
{
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(25))
        .build()?;

    on_progress(SyncProgress {
        stage: "version".to_string(),
        completed: 0,
        total: 4,
        message: "Fetching live Valorant patch version".to_string(),
    });
    let version: ApiEnvelope<VersionData> =
        fetch_json(&client, &format!("{VALORANT_API}/version")).await?;

    on_progress(SyncProgress {
        stage: "agents".to_string(),
        completed: 1,
        total: 4,
        message: "Fetching all playable Valorant agents and abilities".to_string(),
    });
    let raw_agents: ApiEnvelope<Vec<RawAgent>> = fetch_json(
        &client,
        &format!("{VALORANT_API}/agents?isPlayableCharacter=true"),
    )
    .await?;
    if raw_agents.data.is_empty() {
        return Err(IngestError::EmptyRoster);
    }

    on_progress(SyncProgress {
        stage: "maps".to_string(),
        completed: 2,
        total: 4,
        message: "Fetching standard tactical map pool".to_string(),
    });
    let raw_maps: ApiEnvelope<Vec<RawMap>> =
        fetch_json(&client, &format!("{VALORANT_API}/maps")).await?;

    on_progress(SyncProgress {
        stage: "compile".to_string(),
        completed: 3,
        total: 4,
        message: "Compiling tactical profiles, matrices, and 33 rank shards".to_string(),
    });

    let mut agents = Vec::with_capacity(raw_agents.data.len());
    let mut base_rates = BTreeMap::new();

    for raw in raw_agents.data {
        let Some(raw_role) = raw.role else {
            continue;
        };
        let role = Role::from_riot_str(&raw_role.display_name).unwrap_or(Role::Duelist);
        let id = slugify(&raw.display_name);
        let profile = default_agent_profile(&id, role);
        let loadouts = build_agent_loadouts(&id, &raw.display_name, role, profile.flags);

        let abilities: Vec<AbilityInfo> = raw
            .abilities
            .into_iter()
            .filter(|a| !a.display_name.trim().is_empty() && a.slot != "Passive")
            .take(4)
            .map(|a| AbilityInfo {
                slot: a.slot,
                name: a.display_name,
                description: a.description,
                icon_url: a.display_icon.unwrap_or_default(),
            })
            .collect();

        base_rates.insert(
            id.clone(),
            (
                profile.base_winrate,
                profile.base_pickrate,
                profile.base_banrate,
                profile.stats.rank_scaling,
            ),
        );

        agents.push(Agent {
            id,
            name: raw.display_name,
            role,
            description: raw.description,
            portrait_url: raw.display_icon.unwrap_or_default(),
            role_icon_url: raw_role.display_icon.unwrap_or_default(),
            playstyle_tags: profile.playstyle_tags,
            stats: profile.stats,
            flags: profile.flags,
            abilities,
            loadouts,
        });
    }
    agents.sort_by(|a, b| a.name.cmp(&b.name));

    let mut maps = Vec::new();
    for raw_map in raw_maps.data {
        let Some(tactical_desc) = raw_map.tactical_description else {
            continue;
        };
        if tactical_desc.trim().is_empty() {
            continue;
        }
        let id = slugify(&raw_map.display_name);
        let spec = map_tactical_spec(&id, &tactical_desc);
        let mut agent_winrates = BTreeMap::new();
        for agent in &agents {
            let dot = agent.stats.archetype[0] * spec.archetype_favor[0]
                + agent.stats.archetype[1] * spec.archetype_favor[1]
                + agent.stats.archetype[2] * spec.archetype_favor[2];
            let base_wr = base_rates.get(&agent.id).map(|v| v.0).unwrap_or(50.0);
            let map_wr = (base_wr + (dot - 0.34) * 14.0).clamp(43.5, 56.5);
            agent_winrates.insert(agent.id.clone(), (map_wr * 10.0).round() / 10.0);
        }
        maps.push(MapInfo {
            id,
            name: raw_map.display_name,
            layout: spec.layout,
            splash_url: raw_map.splash.unwrap_or_default(),
            attack_bias: spec.attack_bias,
            archetype_favor: spec.archetype_favor,
            agent_winrates,
        });
    }
    maps.sort_by(|a, b| a.name.cmp(&b.name));

    // Populate all 33 Queue x Region x Tier shards with rank- and region-adjusted baseline telemetry.
    let mut telemetry = BTreeMap::new();
    for bucket in TelemetryBucketKey::all_official_buckets() {
        let mut entries = BTreeMap::new();
        let skill = match bucket.queue {
            Queue::Unrated => 0.34,
            Queue::Competitive => bucket.tier.skill_index(),
        };
        let region_bias = match bucket.region {
            Region::Americas => 0.0f32,
            Region::EMEA => 0.35,
            Region::Pacific => -0.30,
        };

        for agent in &agents {
            let (base_wr, base_pr, base_br, rank_scaling) = base_rates
                .get(&agent.id)
                .copied()
                .unwrap_or((50.0, 4.0, 3.0, 0.70));
            let skill_shift = (rank_scaling - 0.68) * (skill - 0.45) * 6.5;
            let role_reg = match agent.role {
                Role::Duelist => -region_bias * 0.6,
                Role::Sentinel => region_bias * 0.6,
                Role::Initiator => region_bias * 0.3,
                Role::Controller => 0.0,
            };
            let wr = (base_wr + skill_shift + role_reg).clamp(44.0, 56.0);
            let pr =
                (base_pr * (1.0 + (rank_scaling - 0.65) * (skill - 0.45) * 0.45)).clamp(1.0, 25.0);
            let br = if bucket.queue == Queue::Unrated || bucket.tier == RankTier::Iron {
                (base_br * 0.35).clamp(0.5, 25.0)
            } else {
                (base_br * (0.75 + skill * 0.45)).clamp(0.5, 35.0)
            };
            entries.insert(
                agent.id.clone(),
                AgentRateEntry {
                    winrate: (wr * 10.0).round() / 10.0,
                    pickrate: (pr * 10.0).round() / 10.0,
                    banrate: (br * 10.0).round() / 10.0,
                },
            );
        }
        telemetry.insert(bucket.key_string(), TelemetryTable { bucket, entries });
    }

    let counters = synthesize_counter_matrix(&agents);
    let synergies = synthesize_synergy_matrix(&agents);

    on_progress(SyncProgress {
        stage: "complete".to_string(),
        completed: 4,
        total: 4,
        message: "Valorant agents, abilities, and maps synced".to_string(),
    });

    Ok(OfficialDataset {
        synced_at_utc: Utc::now().to_rfc3339(),
        patch_version: if version.data.riot_client_version.is_empty() {
            format!("Live Sync {}", Utc::now().format("%Y-%m-%d"))
        } else {
            version.data.riot_client_version
        },
        branch: version.data.branch,
        agents,
        counters,
        synergies,
        maps,
        telemetry,
    })
}

async fn fetch_json<T: for<'de> Deserialize<'de>>(
    client: &reqwest::Client,
    url: &str,
) -> Result<T, IngestError> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|source| IngestError::Http {
            url: url.to_string(),
            source,
        })?;
    let status = response.status();
    if !status.is_success() {
        return Err(IngestError::UnexpectedStatus {
            url: url.to_string(),
            status: status.as_u16(),
        });
    }
    let body = response.text().await.map_err(|source| IngestError::Http {
        url: url.to_string(),
        source,
    })?;
    serde_json::from_str(&body).map_err(|source| IngestError::JsonParse {
        url: url.to_string(),
        source,
    })
}

/// Normalizes Riot display names (such as `KAY/O`) into clean URL/identifier slugs.
pub fn slugify(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut last_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if ch == ' ' && !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_end_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_kayo_and_standard_agent_names() {
        assert_eq!(slugify("KAY/O"), "kayo");
        assert_eq!(slugify("Killjoy"), "killjoy");
        assert_eq!(slugify("Brimstone"), "brimstone");
    }
}
