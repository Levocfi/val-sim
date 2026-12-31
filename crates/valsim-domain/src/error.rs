use thiserror::Error;

/// Represents Valorant domain validation and lookup failures.
#[derive(Debug, Error)]
pub enum DomainError {
    #[error("unknown agent id '{0}'")]
    UnknownAgent(String),
    #[error("unknown map id '{0}'")]
    UnknownMap(String),
    #[error("duplicate agent '{0}' in the same team")]
    DuplicateAgentInTeam(String),
    #[error("loadout slot must be 0 or 1, got {0}")]
    InvalidLoadoutSlot(u8),
    #[error("override value for {field} is out of range ({min}..={max}), got {value}")]
    OverrideOutOfRange {
        field: &'static str,
        min: f32,
        max: f32,
        value: f32,
    },
    #[error("dataset serialization failed: {0}")]
    Serialization(#[from] serde_json::Error),
}
