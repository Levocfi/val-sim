use std::collections::HashMap;

use valsim_domain::{
    AgentLoadoutSelection, AgentOverride, AgentStats, DomainError, LoadoutDelta, OfficialDataset,
    OverrideSet, Role, TeamRoster, TelemetryBucketKey, UtilityFlags,
};

use crate::calibration::CalibrationBundle;
use crate::error::SimError;

/// Compact cache-friendly loadout representation for hot-loop round simulation.
#[derive(Debug, Clone, Copy)]
pub struct CompiledLoadout {
    pub delta: LoadoutDelta,
    pub granted_flags: UtilityFlags,
}

/// Compact cache-friendly agent entry stored in a contiguous slice.
#[derive(Debug, Clone, Copy)]
pub struct CompiledAgent {
    pub role: Role,
    pub stats: AgentStats,
    pub flags: UtilityFlags,
    pub loadouts: [CompiledLoadout; 4],
}

/// Compact map lookup entry with flat per-agent win-rate delta table.
#[derive(Debug, Clone)]
pub struct CompiledMap {
    pub id: String,
    pub attack_bias: f32,
    pub archetype_favor: [f32; 3],
    pub agent_wr_delta: Vec<f32>,
}

/// Stack-allocated 5-agent team handle using flat integer indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompiledTeam {
    pub agents: [usize; 5],
    pub loadouts: [AgentLoadoutSelection; 5],
}

/// Holds flat zero-allocation lookup tables compiled from an `OfficialDataset`.
#[derive(Debug, Clone)]
pub struct CompiledEngine {
    pub agent_count: usize,
    pub agent_ids: Vec<String>,
    agent_index: HashMap<String, usize>,
    pub agents: Vec<CompiledAgent>,
    pub counter_matrix: Vec<f32>,
    pub synergy_matrix: Vec<f32>,
    pub maps: Vec<CompiledMap>,
    map_index: HashMap<String, usize>,
    pub calibration: CalibrationBundle,
}

impl CompiledEngine {
    /// Compiles an `OfficialDataset` with optional overrides and calibration into flat arrays.
    pub fn compile(
        dataset: &OfficialDataset,
        overrides: &OverrideSet,
        calibration: CalibrationBundle,
    ) -> Result<Self, SimError> {
        if dataset.agents.is_empty() {
            return Err(SimError::EmptyDataset);
        }
        overrides.validate()?;

        let agent_count = dataset.agents.len();
        let mut agent_ids = Vec::with_capacity(agent_count);
        let mut agent_index = HashMap::with_capacity(agent_count);
        let mut agents = Vec::with_capacity(agent_count);

        for (idx, agent) in dataset.agents.iter().enumerate() {
            agent_ids.push(agent.id.clone());
            agent_index.insert(agent.id.clone(), idx);
            let stats = apply_override(agent.stats, overrides.agents.get(&agent.id));
            let loadouts = [
                CompiledLoadout {
                    delta: agent.loadouts[0].delta,
                    granted_flags: agent.loadouts[0].granted_flags,
                },
                CompiledLoadout {
                    delta: agent.loadouts[1].delta,
                    granted_flags: agent.loadouts[1].granted_flags,
                },
                CompiledLoadout {
                    delta: agent.loadouts[2].delta,
                    granted_flags: agent.loadouts[2].granted_flags,
                },
                CompiledLoadout {
                    delta: agent.loadouts[3].delta,
                    granted_flags: agent.loadouts[3].granted_flags,
                },
            ];
            agents.push(CompiledAgent {
                role: agent.role,
                stats,
                flags: agent.flags,
                loadouts,
            });
        }

        let mut counter_matrix = vec![0.0f32; agent_count * agent_count];
        for rel in &dataset.counters {
            if let (Some(&src), Some(&dst)) = (
                agent_index.get(&rel.source_id),
                agent_index.get(&rel.target_id),
            ) {
                counter_matrix[src * agent_count + dst] = rel.score;
            }
        }

        let mut synergy_matrix = vec![0.0f32; agent_count * agent_count];
        for rel in &dataset.synergies {
            if let (Some(&src), Some(&dst)) = (
                agent_index.get(&rel.source_id),
                agent_index.get(&rel.target_id),
            ) {
                synergy_matrix[src * agent_count + dst] = rel.score;
                synergy_matrix[dst * agent_count + src] = rel.score;
            }
        }

        let mut maps = Vec::with_capacity(dataset.maps.len());
        let mut map_index = HashMap::with_capacity(dataset.maps.len());
        for (idx, map) in dataset.maps.iter().enumerate() {
            let mut agent_wr_delta = vec![0.0f32; agent_count];
            for (aid, wr) in &map.agent_winrates {
                if let Some(&a_idx) = agent_index.get(aid) {
                    agent_wr_delta[a_idx] = (wr - 50.0) * 0.01;
                }
            }
            map_index.insert(map.id.clone(), idx);
            maps.push(CompiledMap {
                id: map.id.clone(),
                attack_bias: map.attack_bias,
                archetype_favor: map.archetype_favor,
                agent_wr_delta,
            });
        }

        Ok(Self {
            agent_count,
            agent_ids,
            agent_index,
            agents,
            counter_matrix,
            synergy_matrix,
            maps,
            map_index,
            calibration,
        })
    }

    #[inline]
    pub fn agent_idx(&self, id: &str) -> Result<usize, SimError> {
        self.agent_index
            .get(id)
            .copied()
            .ok_or_else(|| SimError::Domain(DomainError::UnknownAgent(id.to_string())))
    }

    #[inline]
    pub fn map_idx(&self, id: &str) -> Result<usize, SimError> {
        self.map_index
            .get(id)
            .copied()
            .ok_or_else(|| SimError::Domain(DomainError::UnknownMap(id.to_string())))
    }

    /// Compiles and validates a 5-agent lineup into a stack-allocated `CompiledTeam`.
    pub fn compile_team(&self, roster: &TeamRoster) -> Result<CompiledTeam, SimError> {
        let mut indices = [0usize; 5];
        for (slot, agent_id) in roster.agents.iter().enumerate() {
            let idx = self.agent_idx(agent_id)?;
            for &prev in &indices[..slot] {
                if prev == idx {
                    return Err(SimError::Domain(DomainError::DuplicateAgentInTeam(
                        agent_id.clone(),
                    )));
                }
            }
            let sel = roster.loadouts[slot];
            if sel.eco > 1 {
                return Err(SimError::Domain(DomainError::InvalidLoadoutSlot(sel.eco)));
            }
            if sel.full_buy > 1 {
                return Err(SimError::Domain(DomainError::InvalidLoadoutSlot(
                    sel.full_buy,
                )));
            }
            indices[slot] = idx;
        }
        Ok(CompiledTeam {
            agents: indices,
            loadouts: roster.loadouts,
        })
    }

    #[inline]
    pub fn counter_score(&self, attacker: usize, defender: usize) -> f32 {
        self.counter_matrix[attacker * self.agent_count + defender]
    }

    #[inline]
    pub fn synergy_score(&self, a: usize, b: usize) -> f32 {
        self.synergy_matrix[a * self.agent_count + b]
    }

    #[inline]
    pub fn calibration_offset(&self, bucket: TelemetryBucketKey, agent_idx: usize) -> f32 {
        self.calibration.offset_for(bucket, agent_idx)
    }

    #[inline]
    pub fn calibration_mae(&self, bucket: TelemetryBucketKey) -> f32 {
        self.calibration.mae_for(bucket)
    }
}

fn apply_override(mut stats: AgentStats, cfg: Option<&AgentOverride>) -> AgentStats {
    let Some(ov) = cfg else {
        return stats;
    };
    if let Some(m) = ov.entry_mult {
        stats.entry_power *= m;
    }
    if let Some(m) = ov.anchor_mult {
        stats.anchor_power *= m;
    }
    if let Some(m) = ov.util_mult {
        stats.util_impact *= m;
    }
    if let Some(m) = ov.first_blood_mult {
        stats.first_blood *= m;
    }
    if let Some(orbs) = ov.ult_orbs {
        stats.ult_orbs = orbs;
    }
    if let Some(power) = ov.base_power {
        stats.base_power = power;
    }
    stats
}
