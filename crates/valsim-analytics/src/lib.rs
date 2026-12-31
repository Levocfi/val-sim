pub mod advisor;
pub mod error;
pub mod loadouts;
pub mod matchup;
pub mod tournament;

pub use advisor::{
    CompCandidateResult, CounterSwapRecommendation, FullCompOptimizationResult, SwapAdvisorRequest,
    optimize_full_comp, recommend_counter_swaps,
};
pub use error::AnalyticsError;
pub use loadouts::{
    AgentCompendiumEntry, AgentLoadoutOptimization, CompendiumFilter, LoadoutBuildScore,
    TeamLoadoutOptimizationResult, optimize_team_loadouts, search_agent_compendium,
};
pub use matchup::{
    AgentImpactScore, CrossRankPoint, MatchupAnalysisRequest, MatchupAnalysisResult,
    MatchupVerdict, analyze_matchup,
};
pub use tournament::{
    MetaTournamentResult, TournamentCacheKey, TournamentStanding, run_meta_tournament,
};

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use valsim_domain::{
        Agent, AgentLoadoutSelection, AgentRateEntry, MapInfo, OfficialDataset, OverrideSet, Queue,
        RankTier, Region, Role, TeamRoster, TelemetryBucketKey, TelemetryTable,
        build_agent_loadouts, default_agent_profile, map_tactical_spec, synthesize_counter_matrix,
        synthesize_synergy_matrix,
    };
    use valsim_sim::{CalibrationBundle, CompiledEngine};

    use super::*;

    fn test_dataset() -> OfficialDataset {
        let specs = [
            ("jett", "Jett", Role::Duelist),
            ("raze", "Raze", Role::Duelist),
            ("neon", "Neon", Role::Duelist),
            ("sova", "Sova", Role::Initiator),
            ("kayo", "KAY/O", Role::Initiator),
            ("fade", "Fade", Role::Initiator),
            ("breach", "Breach", Role::Initiator),
            ("omen", "Omen", Role::Controller),
            ("clove", "Clove", Role::Controller),
            ("viper", "Viper", Role::Controller),
            ("killjoy", "Killjoy", Role::Sentinel),
            ("cypher", "Cypher", Role::Sentinel),
        ];
        let agents: Vec<Agent> = specs
            .into_iter()
            .map(|(id, name, role)| {
                let profile = default_agent_profile(id, role);
                let loadouts = build_agent_loadouts(id, name, role, profile.flags);
                Agent {
                    id: id.to_string(),
                    name: name.to_string(),
                    role,
                    description: format!("{name} tactical kit"),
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

        let counters = synthesize_counter_matrix(&agents);
        let synergies = synthesize_synergy_matrix(&agents);
        let spec = map_tactical_spec("ascent", "A/B Sites");
        let bucket =
            TelemetryBucketKey::normalized(Queue::Competitive, Region::Americas, RankTier::All);
        let mut entries = BTreeMap::new();
        for agent in &agents {
            entries.insert(
                agent.id.clone(),
                AgentRateEntry {
                    winrate: 50.0,
                    pickrate: 10.0,
                    banrate: 5.0,
                },
            );
        }
        let mut telemetry = BTreeMap::new();
        telemetry.insert(bucket.key_string(), TelemetryTable { bucket, entries });

        OfficialDataset {
            synced_at_utc: "2026-12-31T00:00:00Z".to_string(),
            patch_version: "13.11".to_string(),
            branch: "release-13.11".to_string(),
            agents,
            counters,
            synergies,
            maps: vec![MapInfo {
                id: "ascent".to_string(),
                name: "Ascent".to_string(),
                layout: spec.layout,
                splash_url: String::new(),
                attack_bias: spec.attack_bias,
                archetype_favor: spec.archetype_favor,
                agent_winrates: BTreeMap::new(),
            }],
            telemetry,
        }
    }

    #[test]
    fn analytics_pipeline_runs_end_to_end() {
        let ds = test_dataset();
        let Ok(engine) =
            CompiledEngine::compile(&ds, &OverrideSet::default(), CalibrationBundle::default())
        else {
            panic!("engine compile should succeed");
        };
        let bucket =
            TelemetryBucketKey::normalized(Queue::Competitive, Region::Americas, RankTier::All);
        let team_a = TeamRoster {
            agents: [
                "jett".to_string(),
                "sova".to_string(),
                "kayo".to_string(),
                "omen".to_string(),
                "killjoy".to_string(),
            ],
            loadouts: [AgentLoadoutSelection::default(); 5],
        };
        let team_b = TeamRoster {
            agents: [
                "raze".to_string(),
                "fade".to_string(),
                "breach".to_string(),
                "clove".to_string(),
                "cypher".to_string(),
            ],
            loadouts: [AgentLoadoutSelection::default(); 5],
        };

        let Ok(matchup) = analyze_matchup(
            &ds,
            &engine,
            &MatchupAnalysisRequest {
                team_a: team_a.clone(),
                team_b: team_b.clone(),
                map_id: "ascent".to_string(),
                bucket,
                trials: 4_000,
            },
        ) else {
            panic!("matchup analysis should succeed");
        };
        assert_eq!(matchup.cross_rank_curve.len(), 9);

        let Ok(swaps) = recommend_counter_swaps(
            &ds,
            &engine,
            &SwapAdvisorRequest {
                team_a: team_a.clone(),
                team_b: team_b.clone(),
                map_id: "ascent".to_string(),
                bucket,
                locked_slots: [false; 5],
                banned_agents: vec!["viper".to_string()],
                auto_ban_top_4: false,
                trials: 5_000,
            },
        ) else {
            panic!("swap recommendations should succeed");
        };
        assert!(!swaps.is_empty());
        assert!(swaps.iter().all(|s| s.to_agent_id != "viper"));

        let Ok(loadouts) =
            optimize_team_loadouts(&ds, &engine, &team_a, &team_b, "ascent", bucket, 6_000)
        else {
            panic!("loadout optimization should succeed");
        };
        assert_eq!(loadouts.agents.len(), 5);

        let entries = search_agent_compendium(
            &ds,
            &CompendiumFilter {
                role: Some(Role::Controller),
                query: "omen".to_string(),
            },
        );
        assert_eq!(entries.len(), 1);
    }
}
