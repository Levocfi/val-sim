use crate::types::{
    Agent, AgentStats, LoadoutDelta, LoadoutGuide, LoadoutOption, LoadoutStage, MapSiteLayout,
    MetaComp, PairwiseRelation, Role, UtilityFlags,
};

/// Defines tactical bias and archetype favorability for an official Valorant map.
#[derive(Debug, Clone, Copy)]
pub struct MapTacticalSpec {
    pub id: &'static str,
    pub layout: MapSiteLayout,
    pub attack_bias: f32,
    /// Favorability vector `[Fast Execute, Default / Split, Site Control / Retake]`.
    pub archetype_favor: [f32; 3],
}

/// Defines canonical baseline stats, utility flags, and playstyle tags for an agent.
#[derive(Debug, Clone)]
pub struct AgentProfile {
    pub stats: AgentStats,
    pub flags: UtilityFlags,
    pub playstyle_tags: Vec<String>,
    pub base_winrate: f32,
    pub base_pickrate: f32,
    pub base_banrate: f32,
}

/// Looks up tactical map properties by normalized slug with clean fallback for new maps.
pub fn map_tactical_spec(id: &str, tactical_desc: &str) -> MapTacticalSpec {
    match id {
        "ascent" => MapTacticalSpec {
            id: "ascent",
            layout: MapSiteLayout::TwoSite,
            attack_bias: -0.045,
            archetype_favor: [0.22, 0.36, 0.42],
        },
        "bind" => MapTacticalSpec {
            id: "bind",
            layout: MapSiteLayout::TwoSite,
            attack_bias: -0.015,
            archetype_favor: [0.46, 0.24, 0.30],
        },
        "haven" => MapTacticalSpec {
            id: "haven",
            layout: MapSiteLayout::ThreeSite,
            attack_bias: 0.025,
            archetype_favor: [0.30, 0.46, 0.24],
        },
        "split" => MapTacticalSpec {
            id: "split",
            layout: MapSiteLayout::TwoSite,
            attack_bias: -0.040,
            archetype_favor: [0.38, 0.26, 0.36],
        },
        "icebox" => MapTacticalSpec {
            id: "icebox",
            layout: MapSiteLayout::TwoSite,
            attack_bias: 0.030,
            archetype_favor: [0.36, 0.24, 0.40],
        },
        "breeze" => MapTacticalSpec {
            id: "breeze",
            layout: MapSiteLayout::TwoSite,
            attack_bias: 0.035,
            archetype_favor: [0.24, 0.50, 0.26],
        },
        "fracture" => MapTacticalSpec {
            id: "fracture",
            layout: MapSiteLayout::TwoSite,
            attack_bias: 0.040,
            archetype_favor: [0.50, 0.32, 0.18],
        },
        "pearl" => MapTacticalSpec {
            id: "pearl",
            layout: MapSiteLayout::TwoSite,
            attack_bias: 0.020,
            archetype_favor: [0.26, 0.44, 0.30],
        },
        "lotus" => MapTacticalSpec {
            id: "lotus",
            layout: MapSiteLayout::ThreeSite,
            attack_bias: 0.045,
            archetype_favor: [0.42, 0.38, 0.20],
        },
        "sunset" => MapTacticalSpec {
            id: "sunset",
            layout: MapSiteLayout::TwoSite,
            attack_bias: 0.010,
            archetype_favor: [0.34, 0.36, 0.30],
        },
        "abyss" => MapTacticalSpec {
            id: "abyss",
            layout: MapSiteLayout::TwoSite,
            attack_bias: 0.025,
            archetype_favor: [0.32, 0.44, 0.24],
        },
        "corrode" => MapTacticalSpec {
            id: "corrode",
            layout: MapSiteLayout::TwoSite,
            attack_bias: -0.010,
            archetype_favor: [0.36, 0.32, 0.32],
        },
        "summit" => MapTacticalSpec {
            id: "summit",
            layout: MapSiteLayout::TwoSite,
            attack_bias: 0.005,
            archetype_favor: [0.32, 0.38, 0.30],
        },
        _ => {
            let layout = if tactical_desc.contains('C') {
                MapSiteLayout::ThreeSite
            } else {
                MapSiteLayout::TwoSite
            };
            MapTacticalSpec {
                id: "standard",
                layout,
                attack_bias: 0.0,
                archetype_favor: [0.33, 0.34, 0.33],
            }
        }
    }
}

/// Returns 12 curated pro Valorant compositions for quick presets and round-robin tournaments.
pub fn curated_meta_comps() -> Vec<MetaComp> {
    vec![
        MetaComp {
            id: "ascent-classic".to_string(),
            name: "Ascent Classic Control".to_string(),
            archetype: "Site Control".to_string(),
            description: "Sova dart plus KAY/O knife info core anchored by Killjoy and Omen one-ways.".to_string(),
            agents: ["jett", "sova", "kayo", "omen", "killjoy"].map(String::from),
        },
        MetaComp {
            id: "bind-double-controller".to_string(),
            name: "Bind Double Controller".to_string(),
            archetype: "Fast Execute".to_string(),
            description: "Raze satchel space paired with Brimstone-Viper post-plant denial and Skye flashes.".to_string(),
            agents: ["raze", "skye", "gekko", "brimstone", "viper"].map(String::from),
        },
        MetaComp {
            id: "haven-default-split".to_string(),
            name: "Haven 3-Site Default".to_string(),
            archetype: "Default Split".to_string(),
            description: "Cypher global flank watch enabling Neon-Breach crunches across three sites.".to_string(),
            agents: ["neon", "breach", "sova", "omen", "cypher"].map(String::from),
        },
        MetaComp {
            id: "split-double-duelist".to_string(),
            name: "Split Double Duelist".to_string(),
            archetype: "Fast Execute".to_string(),
            description: "Explosive Raze-Jett mid splits supported by Skye pop-flashes and Cypher anchor.".to_string(),
            agents: ["raze", "jett", "skye", "omen", "cypher"].map(String::from),
        },
        MetaComp {
            id: "icebox-wall-postplant".to_string(),
            name: "Icebox Wall Post-Plant".to_string(),
            archetype: "Site Control".to_string(),
            description: "Viper-Harbor layered vision denial securing safe spike plants and orb economy.".to_string(),
            agents: ["jett", "sova", "gekko", "viper", "killjoy"].map(String::from),
        },
        MetaComp {
            id: "lotus-triple-util".to_string(),
            name: "Lotus Raze-Fade Flood".to_string(),
            archetype: "Fast Execute".to_string(),
            description: "Seize plus Paint Shells combo clearing A Rubble with Viper-Omen split control.".to_string(),
            agents: ["raze", "fade", "omen", "viper", "killjoy"].map(String::from),
        },
        MetaComp {
            id: "sunset-breach-cypher".to_string(),
            name: "Sunset Neon-Breach Crunch".to_string(),
            archetype: "Fast Execute".to_string(),
            description: "Stun-amplified Neon entries through Mid Top backed by Cypher B-site lockdown.".to_string(),
            agents: ["neon", "breach", "sova", "omen", "cypher"].map(String::from),
        },
        MetaComp {
            id: "clove-ranked-brawl".to_string(),
            name: "Clove Tempo Skirmish".to_string(),
            archetype: "Fast Execute".to_string(),
            description: "Aggressive post-death smoke uptime with Reyna-Jett first-blood pressure.".to_string(),
            agents: ["jett", "reyna", "gekko", "clove", "cypher"].map(String::from),
        },
        MetaComp {
            id: "astra-global-default".to_string(),
            name: "Astra Global Default".to_string(),
            archetype: "Default Split".to_string(),
            description: "Cross-map Astra stars and Yoru fake-TP pressure forcing defensive over-rotations.".to_string(),
            agents: ["yoru", "fade", "sova", "astra", "vyse"].map(String::from),
        },
        MetaComp {
            id: "chamber-op-pick".to_string(),
            name: "Chamber Op Control".to_string(),
            archetype: "Default Split".to_string(),
            description: "Dual-Operator sightline control pairing Jett and Chamber with Breach flash support.".to_string(),
            agents: ["jett", "breach", "skye", "omen", "chamber"].map(String::from),
        },
        MetaComp {
            id: "tejo-postplant-barrage".to_string(),
            name: "Tejo Post-Plant Barrage".to_string(),
            archetype: "Site Control".to_string(),
            description: "Guided Salvo and Viper snakebites making defuse attempts impossible without smokes.".to_string(),
            agents: ["raze", "tejo", "breach", "viper", "cypher"].map(String::from),
        },
        MetaComp {
            id: "double-sentinel-bunker".to_string(),
            name: "Double Sentinel Lockdown".to_string(),
            archetype: "Site Control".to_string(),
            description: "Deadlock plus Cypher heavy site stall starving fast executes of clock and utility.".to_string(),
            agents: ["iso", "sova", "omen", "cypher", "deadlock"].map(String::from),
        },
    ]
}

#[allow(clippy::too_many_arguments)]
fn stats(
    entry: f32,
    fb: f32,
    anchor: f32,
    post_plant: f32,
    retake: f32,
    util: f32,
    clutch: f32,
    eco: f32,
    ult_orbs: f32,
    ult_impact: f32,
    rank_scaling: f32,
    archetype: [f32; 3],
) -> AgentStats {
    AgentStats {
        entry_power: entry,
        first_blood: fb,
        anchor_power: anchor,
        post_plant,
        retake_power: retake,
        util_impact: util,
        trade_clutch: clutch,
        eco_resilience: eco,
        ult_orbs,
        ult_impact,
        base_power: 1.0,
        rank_scaling,
        archetype,
    }
}

fn flags(list: &[UtilityFlags]) -> UtilityFlags {
    list.iter()
        .copied()
        .fold(UtilityFlags::NONE, UtilityFlags::union)
}

fn tags(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

/// Returns the canonical tactical profile for any Valorant agent ID with role fallback.
pub fn default_agent_profile(id: &str, role: Role) -> AgentProfile {
    use UtilityFlags as F;
    match id {
        // Duelists
        "jett" => AgentProfile {
            stats: stats(
                94.0,
                96.0,
                54.0,
                58.0,
                74.0,
                62.0,
                78.0,
                86.0,
                8.0,
                0.86,
                0.90,
                [0.56, 0.30, 0.14],
            ),
            flags: flags(&[F::ENTRY_DASH, F::OP_SYNERGY, F::MOVEMENT_TECH]),
            playstyle_tags: tags(&["Entry", "Operator", "Dash Space"]),
            base_winrate: 49.4,
            base_pickrate: 11.8,
            base_banrate: 14.0,
        },
        "raze" => AgentProfile {
            stats: stats(
                96.0,
                88.0,
                66.0,
                74.0,
                72.0,
                80.0,
                70.0,
                78.0,
                8.0,
                0.84,
                0.84,
                [0.68, 0.18, 0.14],
            ),
            flags: flags(&[
                F::ENTRY_DASH,
                F::STALL_MOLLY,
                F::MOVEMENT_TECH,
                F::CLOSE_ANCHOR,
            ]),
            playstyle_tags: tags(&["Explosive Entry", "Chip Damage", "Utility Clear"]),
            base_winrate: 50.6,
            base_pickrate: 9.4,
            base_banrate: 16.5,
        },
        "neon" => AgentProfile {
            stats: stats(
                95.0,
                90.0,
                52.0,
                56.0,
                70.0,
                70.0,
                68.0,
                82.0,
                7.0,
                0.82,
                0.88,
                [0.76, 0.16, 0.08],
            ),
            flags: flags(&[F::ENTRY_DASH, F::MOVEMENT_TECH, F::WALL_DENIAL]),
            playstyle_tags: tags(&["Hyper Entry", "Fast Rotate", "Stun Crunch"]),
            base_winrate: 50.8,
            base_pickrate: 7.2,
            base_banrate: 19.2,
        },
        "reyna" => AgentProfile {
            stats: stats(
                76.0,
                92.0,
                58.0,
                54.0,
                66.0,
                52.0,
                84.0,
                76.0,
                6.0,
                0.78,
                0.42,
                [0.46, 0.36, 0.18],
            ),
            flags: flags(&[F::FLASH, F::HEAL_RES]),
            playstyle_tags: tags(&["Skirmisher", "Snowball", "Self-Sustain"]),
            base_winrate: 50.2,
            base_pickrate: 12.6,
            base_banrate: 8.5,
        },
        "phoenix" => AgentProfile {
            stats: stats(
                80.0,
                82.0,
                64.0,
                66.0,
                72.0,
                72.0,
                72.0,
                76.0,
                6.0,
                0.80,
                0.44,
                [0.54, 0.24, 0.22],
            ),
            flags: flags(&[F::FLASH, F::STALL_MOLLY, F::WALL_DENIAL, F::HEAL_RES]),
            playstyle_tags: tags(&["Pop Flash", "Fast Ult", "Self-Sufficient"]),
            base_winrate: 51.1,
            base_pickrate: 5.4,
            base_banrate: 2.1,
        },
        "yoru" => AgentProfile {
            stats: stats(
                82.0,
                84.0,
                60.0,
                64.0,
                78.0,
                82.0,
                80.0,
                74.0,
                7.0,
                0.86,
                0.94,
                [0.34, 0.50, 0.16],
            ),
            flags: flags(&[F::FLASH, F::MOVEMENT_TECH, F::RECON_INFO, F::OP_SYNERGY]),
            playstyle_tags: tags(&["Lurk Split", "Flash TP", "High Skill"]),
            base_winrate: 48.6,
            base_pickrate: 4.8,
            base_banrate: 7.4,
        },
        "iso" => AgentProfile {
            stats: stats(
                78.0,
                92.0,
                60.0,
                58.0,
                68.0,
                66.0,
                76.0,
                80.0,
                7.0,
                0.82,
                0.62,
                [0.46, 0.34, 0.20],
            ),
            flags: flags(&[F::VULNERABLE, F::ANTI_OP, F::WALL_DENIAL]),
            playstyle_tags: tags(&["Shield Duel", "Anti-Op", "Fragging"]),
            base_winrate: 51.4,
            base_pickrate: 6.1,
            base_banrate: 11.8,
        },
        "waylay" => AgentProfile {
            stats: stats(
                92.0,
                88.0,
                56.0,
                60.0,
                74.0,
                74.0,
                72.0,
                78.0,
                8.0,
                0.82,
                0.86,
                [0.70, 0.20, 0.10],
            ),
            flags: flags(&[F::ENTRY_DASH, F::MOVEMENT_TECH, F::STALL_MOLLY]),
            playstyle_tags: tags(&["Refract Entry", "Dive Space", "Hinder"]),
            base_winrate: 49.9,
            base_pickrate: 6.6,
            base_banrate: 13.0,
        },
        "hush" => AgentProfile {
            stats: stats(
                86.0,
                88.0,
                58.0,
                64.0,
                72.0,
                72.0,
                80.0,
                76.0,
                7.0,
                0.80,
                0.82,
                [0.44, 0.42, 0.14],
            ),
            flags: flags(&[F::ENTRY_DASH, F::FLASH, F::MOVEMENT_TECH]),
            playstyle_tags: tags(&["Ambush Duelist", "Flank Split", "Pick"]),
            base_winrate: 50.3,
            base_pickrate: 5.9,
            base_banrate: 9.2,
        },
        // Initiators
        "sova" => AgentProfile {
            stats: stats(
                62.0,
                66.0,
                72.0,
                86.0,
                86.0,
                94.0,
                74.0,
                70.0,
                8.0,
                0.84,
                0.78,
                [0.22, 0.40, 0.38],
            ),
            flags: flags(&[F::RECON_INFO, F::ANTI_OP, F::POST_PLANT]),
            playstyle_tags: tags(&["Recon Info", "Drone Clear", "Post-Plant"]),
            base_winrate: 50.5,
            base_pickrate: 8.6,
            base_banrate: 6.2,
        },
        "fade" => AgentProfile {
            stats: stats(
                70.0,
                68.0,
                70.0,
                74.0,
                84.0,
                90.0,
                72.0,
                72.0,
                8.0,
                0.86,
                0.74,
                [0.48, 0.28, 0.24],
            ),
            flags: flags(&[F::RECON_INFO, F::ANTI_OP, F::VULNERABLE]),
            playstyle_tags: tags(&["Prowler Clear", "Seize Combo", "Flood"]),
            base_winrate: 50.1,
            base_pickrate: 5.8,
            base_banrate: 3.8,
        },
        "skye" => AgentProfile {
            stats: stats(
                74.0,
                74.0,
                68.0,
                68.0,
                82.0,
                88.0,
                74.0,
                74.0,
                8.0,
                0.82,
                0.74,
                [0.44, 0.34, 0.22],
            ),
            flags: flags(&[F::FLASH, F::RECON_INFO, F::HEAL_RES, F::ANTI_OP]),
            playstyle_tags: tags(&["Info Flash", "Dog Clear", "Team Heal"]),
            base_winrate: 49.6,
            base_pickrate: 5.5,
            base_banrate: 3.2,
        },
        "breach" => AgentProfile {
            stats: stats(
                76.0,
                70.0,
                72.0,
                78.0,
                86.0,
                92.0,
                66.0,
                70.0,
                9.0,
                0.90,
                0.80,
                [0.58, 0.18, 0.24],
            ),
            flags: flags(&[F::FLASH, F::STALL_MOLLY, F::ANTI_OP, F::POST_PLANT]),
            playstyle_tags: tags(&["Stun Crunch", "Flash Support", "Retake Ult"]),
            base_winrate: 49.2,
            base_pickrate: 4.9,
            base_banrate: 6.8,
        },
        "kayo" => AgentProfile {
            stats: stats(
                74.0,
                74.0,
                74.0,
                72.0,
                86.0,
                90.0,
                72.0,
                74.0,
                8.0,
                0.90,
                0.84,
                [0.34, 0.30, 0.36],
            ),
            flags: flags(&[F::FLASH, F::RECON_INFO, F::SUPPRESS_EMP, F::STALL_MOLLY]),
            playstyle_tags: tags(&["Suppress", "Pop Flash", "Anti-Sentinel"]),
            base_winrate: 48.2,
            base_pickrate: 4.2,
            base_banrate: 2.9,
        },
        "gekko" => AgentProfile {
            stats: stats(
                74.0,
                70.0,
                68.0,
                84.0,
                82.0,
                88.0,
                74.0,
                76.0,
                8.0,
                0.86,
                0.56,
                [0.46, 0.24, 0.30],
            ),
            flags: flags(&[F::FLASH, F::RECON_INFO, F::POST_PLANT, F::STALL_MOLLY]),
            playstyle_tags: tags(&["Wingman Plant", "Recyclable Util", "Flood"]),
            base_winrate: 51.0,
            base_pickrate: 7.4,
            base_banrate: 5.1,
        },
        "tejo" => AgentProfile {
            stats: stats(
                70.0,
                68.0,
                74.0,
                92.0,
                86.0,
                92.0,
                70.0,
                72.0,
                9.0,
                0.90,
                0.72,
                [0.36, 0.24, 0.40],
            ),
            flags: flags(&[
                F::RECON_INFO,
                F::STALL_MOLLY,
                F::POST_PLANT,
                F::SUPPRESS_EMP,
            ]),
            playstyle_tags: tags(&["Guided Salvo", "Post-Plant", "Anchor Clear"]),
            base_winrate: 51.3,
            base_pickrate: 7.8,
            base_banrate: 15.4,
        },
        // Controllers
        "omen" => AgentProfile {
            stats: stats(
                74.0,
                74.0,
                76.0,
                74.0,
                84.0,
                90.0,
                82.0,
                78.0,
                7.0,
                0.74,
                0.80,
                [0.38, 0.36, 0.26],
            ),
            flags: flags(&[F::SMOKES, F::FLASH, F::MOVEMENT_TECH, F::GLOBAL_UTIL]),
            playstyle_tags: tags(&["One-Way Smokes", "Paranoia", "Flex Controller"]),
            base_winrate: 50.4,
            base_pickrate: 10.6,
            base_banrate: 9.8,
        },
        "clove" => AgentProfile {
            stats: stats(
                78.0,
                82.0,
                68.0,
                72.0,
                76.0,
                80.0,
                84.0,
                80.0,
                8.0,
                0.82,
                0.48,
                [0.54, 0.28, 0.18],
            ),
            flags: flags(&[F::SMOKES, F::HEAL_RES, F::VULNERABLE]),
            playstyle_tags: tags(&["Post-Death Smokes", "Ranked Skirmish", "Self-Revive"]),
            base_winrate: 52.6,
            base_pickrate: 12.2,
            base_banrate: 22.0,
        },
        "viper" => AgentProfile {
            stats: stats(
                58.0,
                62.0,
                90.0,
                92.0,
                78.0,
                92.0,
                78.0,
                72.0,
                9.0,
                0.92,
                0.88,
                [0.16, 0.36, 0.48],
            ),
            flags: flags(&[
                F::SMOKES,
                F::WALL_DENIAL,
                F::STALL_MOLLY,
                F::POST_PLANT,
                F::VULNERABLE,
            ]),
            playstyle_tags: tags(&["Lurk Wall", "Site Anchor", "Post-Plant"]),
            base_winrate: 49.0,
            base_pickrate: 5.2,
            base_banrate: 8.6,
        },
        "brimstone" => AgentProfile {
            stats: stats(
                72.0,
                66.0,
                74.0,
                90.0,
                76.0,
                86.0,
                72.0,
                74.0,
                8.0,
                0.88,
                0.44,
                [0.52, 0.16, 0.32],
            ),
            flags: flags(&[F::SMOKES, F::STALL_MOLLY, F::POST_PLANT]),
            playstyle_tags: tags(&["Stim Execute", "Triple Smoke", "Orbital Post-Plant"]),
            base_winrate: 51.5,
            base_pickrate: 5.6,
            base_banrate: 2.0,
        },
        "astra" => AgentProfile {
            stats: stats(
                62.0,
                62.0,
                82.0,
                84.0,
                86.0,
                94.0,
                76.0,
                70.0,
                7.0,
                0.86,
                0.92,
                [0.18, 0.46, 0.36],
            ),
            flags: flags(&[
                F::SMOKES,
                F::STALL_MOLLY,
                F::GLOBAL_UTIL,
                F::POST_PLANT,
                F::WALL_DENIAL,
            ]),
            playstyle_tags: tags(&["Global Stars", "Suck/Stun", "High Coordination"]),
            base_winrate: 49.5,
            base_pickrate: 3.1,
            base_banrate: 2.4,
        },
        "harbor" => AgentProfile {
            stats: stats(
                68.0,
                62.0,
                70.0,
                80.0,
                80.0,
                84.0,
                68.0,
                72.0,
                7.0,
                0.82,
                0.72,
                [0.40, 0.24, 0.36],
            ),
            flags: flags(&[F::SMOKES, F::WALL_DENIAL, F::POST_PLANT]),
            playstyle_tags: tags(&["Cove Plant", "Cascade Push", "Double Smoke"]),
            base_winrate: 48.0,
            base_pickrate: 1.9,
            base_banrate: 0.8,
        },
        "miks" => AgentProfile {
            stats: stats(
                68.0,
                66.0,
                76.0,
                80.0,
                82.0,
                88.0,
                74.0,
                74.0,
                8.0,
                0.84,
                0.74,
                [0.34, 0.34, 0.32],
            ),
            flags: flags(&[F::SMOKES, F::STALL_MOLLY, F::GLOBAL_UTIL]),
            playstyle_tags: tags(&["Zone Controller", "Tempo Smoke", "Flex"]),
            base_winrate: 50.1,
            base_pickrate: 4.5,
            base_banrate: 4.0,
        },
        // Sentinels
        "cypher" => AgentProfile {
            stats: stats(
                58.0,
                66.0,
                94.0,
                74.0,
                74.0,
                90.0,
                82.0,
                74.0,
                6.0,
                0.80,
                0.76,
                [0.16, 0.44, 0.40],
            ),
            flags: flags(&[
                F::FLANK_WATCH,
                F::RECON_INFO,
                F::GLOBAL_UTIL,
                F::CLOSE_ANCHOR,
            ]),
            playstyle_tags: tags(&["Global Trips", "Solo Anchor", "Lurk Info"]),
            base_winrate: 51.6,
            base_pickrate: 9.8,
            base_banrate: 18.4,
        },
        "killjoy" => AgentProfile {
            stats: stats(
                56.0,
                64.0,
                92.0,
                86.0,
                80.0,
                90.0,
                76.0,
                72.0,
                9.0,
                0.92,
                0.66,
                [0.18, 0.30, 0.52],
            ),
            flags: flags(&[F::FLANK_WATCH, F::STALL_MOLLY, F::POST_PLANT, F::VULNERABLE]),
            playstyle_tags: tags(&["Lockdown Ult", "Swarm Stall", "Site Anchor"]),
            base_winrate: 51.8,
            base_pickrate: 7.9,
            base_banrate: 9.5,
        },
        "chamber" => AgentProfile {
            stats: stats(
                72.0,
                90.0,
                74.0,
                62.0,
                72.0,
                68.0,
                80.0,
                92.0,
                8.0,
                0.88,
                0.84,
                [0.22, 0.54, 0.24],
            ),
            flags: flags(&[F::FLANK_WATCH, F::OP_SYNERGY, F::MOVEMENT_TECH]),
            playstyle_tags: tags(&["Eco Sheriff", "Operator Anchor", "Off-Angle"]),
            base_winrate: 49.5,
            base_pickrate: 6.2,
            base_banrate: 4.5,
        },
        "sage" => AgentProfile {
            stats: stats(
                60.0,
                64.0,
                82.0,
                80.0,
                74.0,
                80.0,
                74.0,
                72.0,
                8.0,
                0.86,
                0.38,
                [0.26, 0.24, 0.50],
            ),
            flags: flags(&[F::WALL_DENIAL, F::STALL_MOLLY, F::HEAL_RES, F::POST_PLANT]),
            playstyle_tags: tags(&["Barrier Plant", "Slow Stall", "Resurrect"]),
            base_winrate: 51.2,
            base_pickrate: 8.1,
            base_banrate: 1.8,
        },
        "deadlock" => AgentProfile {
            stats: stats(
                60.0,
                64.0,
                88.0,
                80.0,
                76.0,
                84.0,
                74.0,
                72.0,
                7.0,
                0.84,
                0.64,
                [0.20, 0.26, 0.54],
            ),
            flags: flags(&[
                F::WALL_DENIAL,
                F::STALL_MOLLY,
                F::CLOSE_ANCHOR,
                F::POST_PLANT,
            ]),
            playstyle_tags: tags(&["Barrier Mesh", "GravNet Stall", "Anti-Rush"]),
            base_winrate: 51.4,
            base_pickrate: 4.4,
            base_banrate: 3.1,
        },
        "vyse" => AgentProfile {
            stats: stats(
                62.0,
                66.0,
                90.0,
                76.0,
                80.0,
                88.0,
                74.0,
                74.0,
                8.0,
                0.88,
                0.74,
                [0.18, 0.32, 0.50],
            ),
            flags: flags(&[
                F::FLANK_WATCH,
                F::FLASH,
                F::WALL_DENIAL,
                F::STALL_MOLLY,
                F::CLOSE_ANCHOR,
            ]),
            playstyle_tags: tags(&["Shear Trap", "Arc Rose Flash", "Anti-Execute"]),
            base_winrate: 51.2,
            base_pickrate: 5.1,
            base_banrate: 6.0,
        },
        "veto" => AgentProfile {
            stats: stats(
                62.0,
                66.0,
                88.0,
                78.0,
                78.0,
                86.0,
                74.0,
                74.0,
                8.0,
                0.84,
                0.70,
                [0.20, 0.30, 0.50],
            ),
            flags: flags(&[F::FLANK_WATCH, F::SUPPRESS_EMP, F::STALL_MOLLY]),
            playstyle_tags: tags(&["Area Denial", "Anti-Util", "Anchor"]),
            base_winrate: 50.6,
            base_pickrate: 4.8,
            base_banrate: 5.4,
        },
        _ => match role {
            Role::Duelist => AgentProfile {
                stats: stats(
                    88.0,
                    88.0,
                    58.0,
                    60.0,
                    72.0,
                    68.0,
                    76.0,
                    78.0,
                    7.0,
                    0.82,
                    0.78,
                    [0.60, 0.26, 0.14],
                ),
                flags: flags(&[F::ENTRY_DASH, F::MOVEMENT_TECH]),
                playstyle_tags: tags(&["Duelist", "Entry"]),
                base_winrate: 50.0,
                base_pickrate: 5.0,
                base_banrate: 5.0,
            },
            Role::Initiator => AgentProfile {
                stats: stats(
                    72.0,
                    70.0,
                    72.0,
                    78.0,
                    84.0,
                    90.0,
                    72.0,
                    72.0,
                    8.0,
                    0.86,
                    0.74,
                    [0.40, 0.32, 0.28],
                ),
                flags: flags(&[F::RECON_INFO, F::FLASH]),
                playstyle_tags: tags(&["Initiator", "Info"]),
                base_winrate: 50.0,
                base_pickrate: 5.0,
                base_banrate: 4.0,
            },
            Role::Controller => AgentProfile {
                stats: stats(
                    68.0,
                    66.0,
                    78.0,
                    82.0,
                    82.0,
                    88.0,
                    76.0,
                    74.0,
                    8.0,
                    0.84,
                    0.72,
                    [0.34, 0.34, 0.32],
                ),
                flags: flags(&[F::SMOKES, F::POST_PLANT]),
                playstyle_tags: tags(&["Controller", "Smokes"]),
                base_winrate: 50.0,
                base_pickrate: 5.0,
                base_banrate: 4.0,
            },
            Role::Sentinel => AgentProfile {
                stats: stats(
                    60.0,
                    66.0,
                    88.0,
                    78.0,
                    76.0,
                    86.0,
                    76.0,
                    74.0,
                    8.0,
                    0.84,
                    0.68,
                    [0.18, 0.34, 0.48],
                ),
                flags: flags(&[F::FLANK_WATCH, F::STALL_MOLLY]),
                playstyle_tags: tags(&["Sentinel", "Anchor"]),
                base_winrate: 50.0,
                base_pickrate: 5.0,
                base_banrate: 4.0,
            },
        },
    }
}

/// Builds the four tactical buy/loadout stances `[eco_0, eco_1, full_0, full_1]` for an agent.
pub fn build_agent_loadouts(
    agent_id: &str,
    agent_name: &str,
    role: Role,
    flags: UtilityFlags,
) -> [LoadoutOption; 4] {
    let op_user = flags.contains(UtilityFlags::OP_SYNERGY);
    let close_anchor = flags.contains(UtilityFlags::CLOSE_ANCHOR) || role == Role::Controller;

    let eco_0 = LoadoutOption {
        agent_id: agent_id.to_string(),
        stage: LoadoutStage::EcoPistol,
        slot: 0,
        name: "Full Util + Ghost".to_string(),
        description: "Prioritizes full utility kit with silenced precision sidearm for pistol and eco rounds.".to_string(),
        is_meta: role != Role::Duelist,
        archetype: "Utility Tempo".to_string(),
        delta: LoadoutDelta {
            util_impact: 6.5,
            post_plant: 4.5,
            retake_power: 4.0,
            eco_resilience: 4.0,
            ..Default::default()
        },
        granted_flags: UtilityFlags::NONE,
        guide: LoadoutGuide {
            best_against: vec!["Fast executes relying on utility trades".to_string()],
            best_with: vec!["Structured double-initiator or controller defaults".to_string()],
            best_maps: vec!["Ascent, Haven, Lotus".to_string()],
            avoid_when: vec!["Playing pure dry-aim mid duels without teammates".to_string()],
            decision_rule: format!("Buy Full Util + Ghost on {agent_name} when team executes rely on utility layering."),
        },
    };

    let eco_1 = LoadoutOption {
        agent_id: agent_id.to_string(),
        stage: LoadoutStage::EcoPistol,
        slot: 1,
        name: "Sheriff / Armor Pick".to_string(),
        description: "Invests in 1-tap Sheriff or Light Armor + Frenzy for high first-blood upset rate on pistols and ecos.".to_string(),
        is_meta: role == Role::Duelist,
        archetype: "First-Blood Upset".to_string(),
        delta: LoadoutDelta {
            entry_power: 5.5,
            first_blood: 8.5,
            eco_resilience: 8.0,
            trade_clutch: 4.5,
            skill_scaling: 0.08,
            ..Default::default()
        },
        granted_flags: UtilityFlags::NONE,
        guide: LoadoutGuide {
            best_against: vec!["Long-range rifle bonuses and predictable wide swings".to_string()],
            best_with: vec!["Flash initiators setting up isolated opening fights".to_string()],
            best_maps: vec!["Breeze, Icebox, Pearl".to_string()],
            avoid_when: vec!["Team lacks smokes or recon utility for site entry".to_string()],
            decision_rule: format!("Run Sheriff / Armor Pick on {agent_name} to punish enemy bonus rounds with opening picks."),
        },
    };

    let full_0 = LoadoutOption {
        agent_id: agent_id.to_string(),
        stage: LoadoutStage::FullBuy,
        slot: 0,
        name: "Vandal Heavy Buy".to_string(),
        description: "Standard 1-tap Vandal + Heavy Shields optimizing long-range first bloods and headshot trades.".to_string(),
        is_meta: !close_anchor,
        archetype: "Precision Rifle".to_string(),
        delta: LoadoutDelta {
            entry_power: 6.5,
            first_blood: 7.5,
            retake_power: 5.5,
            trade_clutch: 6.0,
            skill_scaling: 0.07,
            ..Default::default()
        },
        granted_flags: UtilityFlags::NONE,
        guide: LoadoutGuide {
            best_against: vec!["Long sightline duels and isolated mid control fights".to_string()],
            best_with: vec!["Recon initiators and flash-swing entries".to_string()],
            best_maps: vec!["Breeze, Icebox, Ascent, Haven".to_string()],
            avoid_when: vec!["Spamming through dense double-controller smokes".to_string()],
            decision_rule: format!("Equip Vandal Heavy Buy on {agent_name} for clean sightline trades and opening duels."),
        },
    };

    let full_1 = if op_user {
        LoadoutOption {
            agent_id: agent_id.to_string(),
            stage: LoadoutStage::FullBuy,
            slot: 1,
            name: "Operator Sightline Lock".to_string(),
            description: "High-impact Operator turret anchoring lanes and forcing enemy anti-Op utility every round.".to_string(),
            is_meta: false,
            archetype: "Operator Lockdown".to_string(),
            delta: LoadoutDelta {
                first_blood: 13.0,
                anchor_power: 10.5,
                entry_power: -3.5,
                retake_power: -2.5,
                skill_scaling: 0.12,
                ..Default::default()
            },
            granted_flags: UtilityFlags::OP_SYNERGY,
            guide: LoadoutGuide {
                best_against: vec!["Comps lacking recon drones, flashes, or jump-spot discipline".to_string()],
                best_with: vec!["Info initiators calling early pushes so the Op rotates cleanly".to_string()],
                best_maps: vec!["Ascent, Breeze, Haven, Icebox".to_string()],
                avoid_when: vec!["Enemy runs heavy Sova + Breach + Fade anti-Op utility".to_string()],
                decision_rule: format!("Pull Operator Sightline Lock on {agent_name} whenever economy supports 4,700c and enemy lacks anti-Op info."),
            },
        }
    } else {
        LoadoutOption {
            agent_id: agent_id.to_string(),
            stage: LoadoutStage::FullBuy,
            slot: 1,
            name: "Phantom Smoke-Spam".to_string(),
            description: "Silenced tracer-free Phantom excelling inside smokes, close site anchors, and multi-kill spray transfers.".to_string(),
            is_meta: close_anchor,
            archetype: "Smoke & Anchor Spray".to_string(),
            delta: LoadoutDelta {
                anchor_power: 9.5,
                post_plant: 7.0,
                util_impact: 4.5,
                trade_clutch: 5.5,
                ..Default::default()
            },
            granted_flags: UtilityFlags::CLOSE_ANCHOR,
            guide: LoadoutGuide {
                best_against: vec!["Fast 5-man site floods and double-controller smoke executes".to_string()],
                best_with: vec!["Omen, Viper, Cypher cages, and Astra smoke setups".to_string()],
                best_maps: vec!["Split, Bind, Lotus, Sunset".to_string()],
                avoid_when: vec!["Taking repeated 35m+ dry duels on Breeze or Abyss".to_string()],
                decision_rule: format!("Run Phantom Smoke-Spam on {agent_name} when anchoring close chokes or spraying through cages and smokes."),
            },
        }
    };

    [eco_0, eco_1, full_0, full_1]
}

/// Compiles directional agent-vs-agent counter relationships with tactical reasons.
pub fn synthesize_counter_matrix(agents: &[Agent]) -> Vec<PairwiseRelation> {
    use UtilityFlags as F;
    let mut relations = Vec::new();

    let explicit: &[(&str, &str, f32, &str)] = &[
        (
            "kayo",
            "cypher",
            0.90,
            "ZERO/point knife suppresses trips and cages before the execute lands.",
        ),
        (
            "kayo",
            "killjoy",
            0.88,
            "Suppression disables turret, alarmbot, and Lockdown setups cleanly.",
        ),
        (
            "kayo",
            "chamber",
            0.82,
            "Suppression strips Rendezvous escape and disables Tour de Force.",
        ),
        (
            "sova",
            "cypher",
            0.86,
            "Shock Darts break standard tripwires and Owl Drone clears cages safely.",
        ),
        (
            "sova",
            "jett",
            0.74,
            "Owl Drone and Recon Bolt flush Jett off Operator angles.",
        ),
        (
            "raze",
            "cypher",
            0.88,
            "Paint Shells and Boom Bot clear tripwires and cages without dry-peeking.",
        ),
        (
            "raze",
            "killjoy",
            0.84,
            "Explosive utility destroys nanoswarms and turret from cover.",
        ),
        (
            "raze",
            "sage",
            0.76,
            "Satchels and Paint Shells shatter Barrier Orb instantly.",
        ),
        (
            "cypher",
            "jett",
            0.82,
            "Unbreakable site trips halt dash entries mid-air for free kills.",
        ),
        (
            "cypher",
            "neon",
            0.86,
            "Tripwires stop high-speed Sprint entries and punish fast crunches.",
        ),
        (
            "cypher",
            "raze",
            0.70,
            "Deep site setups and cages isolate Raze after satchel entry.",
        ),
        (
            "breach",
            "jett",
            0.78,
            "Fault Line and Aftershock force Operator players off every off-angle.",
        ),
        (
            "breach",
            "chamber",
            0.80,
            "Long-range stuns and flashes punish static Operator holds.",
        ),
        (
            "iso",
            "jett",
            0.84,
            "Double Tap shield absorbs the first Operator body shot cleanly.",
        ),
        (
            "iso",
            "chamber",
            0.84,
            "Double Tap shield neutralizes Headhunter and Tour de Force 1-taps.",
        ),
        (
            "tejo",
            "killjoy",
            0.86,
            "Guided Salvo deletes Killjoy Lockdown and back-site anchors on demand.",
        ),
        (
            "tejo",
            "cypher",
            0.82,
            "Salvo clears anchor cubbies and breaks site setups from safety.",
        ),
        (
            "vyse",
            "neon",
            0.82,
            "Shear wall splits Neon from her follow-up pack on entry.",
        ),
        (
            "vyse",
            "raze",
            0.78,
            "Shear wall and Razorvine isolate explosive entries cleanly.",
        ),
        (
            "deadlock",
            "neon",
            0.78,
            "Sonic Sensors trigger instantly on Neon sprint and punish fast floods.",
        ),
        (
            "fade",
            "cypher",
            0.76,
            "Prowlers trigger trips and flush back-site cage holds.",
        ),
        (
            "viper",
            "chamber",
            0.72,
            "Toxic Screen cuts long Operator sightlines across wide maps.",
        ),
        (
            "yoru",
            "cypher",
            0.76,
            "Fakeout clone pops trips and triggers cages before the real entry.",
        ),
    ];

    for a in agents {
        for b in agents {
            if a.id == b.id {
                continue;
            }
            if let Some((_, _, score, reason)) = explicit
                .iter()
                .find(|(src, dst, _, _)| *src == a.id && *dst == b.id)
            {
                relations.push(PairwiseRelation {
                    source_id: a.id.clone(),
                    target_id: b.id.clone(),
                    score: *score,
                    reason: (*reason).to_string(),
                });
                continue;
            }

            let mut score = 0.0f32;
            let mut reason: Option<&'static str> = None;

            if a.flags.contains(F::SUPPRESS_EMP) && b.role == Role::Sentinel {
                score += 0.44;
                reason = Some("Suppression disables sentinel site anchors and traps.");
            }
            if a.flags.contains(F::ANTI_OP) && b.flags.contains(F::OP_SYNERGY) {
                score += 0.40;
                reason = Some("Recon and stun utility pushes Operator agents off power angles.");
            }
            if a.flags.contains(F::FLANK_WATCH) && b.flags.contains(F::ENTRY_DASH) {
                score += 0.34;
                reason = Some("Passive traps slow explosive entry timing and catch flanks.");
            }
            if a.flags.contains(F::STALL_MOLLY) && b.flags.contains(F::ENTRY_DASH) {
                score += 0.30;
                if reason.is_none() {
                    reason =
                        Some("Choke stall utility separates entry duelists from their trade pack.");
                }
            }
            if a.flags.contains(F::FLASH) && b.flags.contains(F::OP_SYNERGY) {
                score += 0.28;
                if reason.is_none() {
                    reason = Some("Pop-flashes break static Operator sightline holds.");
                }
            }

            if score >= 0.28 {
                relations.push(PairwiseRelation {
                    source_id: a.id.clone(),
                    target_id: b.id.clone(),
                    score: score.min(0.85),
                    reason: reason
                        .unwrap_or("Favorable tactical kit interaction.")
                        .to_string(),
                });
            }
        }
    }
    relations
}

/// Compiles agent-with-agent utility synergy relationships with tactical reasons.
pub fn synthesize_synergy_matrix(agents: &[Agent]) -> Vec<PairwiseRelation> {
    use UtilityFlags as F;
    let mut relations = Vec::new();

    let explicit: &[(&str, &str, f32, &str)] = &[
        (
            "breach",
            "neon",
            0.92,
            "Fault Line and Flashpoint turn Neon slides into uncontested site takes.",
        ),
        (
            "breach",
            "jett",
            0.86,
            "Stun plus dash timing clears deep site anchors before they reset.",
        ),
        (
            "fade",
            "raze",
            0.92,
            "Seize tether plus Paint Shells guarantees multi-kill choke clears.",
        ),
        (
            "sova",
            "jett",
            0.86,
            "Recon Bolt wallbangs and drone info feed Jett dash entries.",
        ),
        (
            "sova",
            "kayo",
            0.84,
            "Combined dart, knife, and flash layering dominates Ascent-style control.",
        ),
        (
            "omen",
            "jett",
            0.84,
            "Paranoia blind paired with Tailwind entry wins contested site hits.",
        ),
        (
            "omen",
            "viper",
            0.86,
            "Double-controller dome plus wall covers lurks, executes, and retakes.",
        ),
        (
            "brimstone",
            "viper",
            0.84,
            "Layered smokes and dual mollies lock down Bind post-plant rounds.",
        ),
        (
            "skye",
            "raze",
            0.84,
            "Trailblazer info and Guiding Light flashes set up clean satchel entries.",
        ),
        (
            "gekko",
            "raze",
            0.82,
            "Dizzy flash and Wingman plant pressure amplify fast site floods.",
        ),
        (
            "astra",
            "killjoy",
            0.80,
            "Gravity Well pulls defenders directly into Nanoswarm damage.",
        ),
        (
            "tejo",
            "breach",
            0.84,
            "Stunned anchors cannot escape Guided Salvo barrages.",
        ),
        (
            "deadlock",
            "raze",
            0.80,
            "GravNet traps enemies directly inside Paint Shells blast radius.",
        ),
        (
            "yoru",
            "omen",
            0.80,
            "Dual blinds and global teleports overload defensive rotation reads.",
        ),
    ];

    for i in 0..agents.len() {
        for j in (i + 1)..agents.len() {
            let a = &agents[i];
            let b = &agents[j];
            if let Some((_, _, score, reason)) = explicit
                .iter()
                .find(|(s, d, _, _)| (*s == a.id && *d == b.id) || (*s == b.id && *d == a.id))
            {
                relations.push(PairwiseRelation {
                    source_id: a.id.clone(),
                    target_id: b.id.clone(),
                    score: *score,
                    reason: (*reason).to_string(),
                });
                continue;
            }

            let mut score = 0.0f32;
            let mut reason: Option<&'static str> = None;

            if (a.flags.contains(F::FLASH) && b.flags.contains(F::ENTRY_DASH))
                || (b.flags.contains(F::FLASH) && a.flags.contains(F::ENTRY_DASH))
            {
                score += 0.42;
                reason = Some("Flash support enables high-tempo entry space creation.");
            }
            if (a.flags.contains(F::RECON_INFO) && b.flags.contains(F::POST_PLANT))
                || (b.flags.contains(F::RECON_INFO) && a.flags.contains(F::POST_PLANT))
            {
                score += 0.34;
                if reason.is_none() {
                    reason = Some("Recon info confirms exact post-plant and retake timings.");
                }
            }
            if (a.flags.contains(F::SMOKES) && b.flags.contains(F::FLANK_WATCH))
                || (b.flags.contains(F::SMOKES) && a.flags.contains(F::FLANK_WATCH))
            {
                score += 0.32;
                if reason.is_none() {
                    reason = Some("Smokes and flank trips form a complete macro control backbone.");
                }
            }

            if score >= 0.30 {
                relations.push(PairwiseRelation {
                    source_id: a.id.clone(),
                    target_id: b.id.clone(),
                    score: score.min(0.75),
                    reason: reason
                        .unwrap_or("Complementary tactical utility.")
                        .to_string(),
                });
            }
        }
    }
    relations
}
