use thiserror::Error;
use valsim_domain::DomainError;
use valsim_sim::SimError;

/// Represents analytical and optimization failures.
#[derive(Debug, Error)]
pub enum AnalyticsError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error(transparent)]
    Sim(#[from] SimError),
    #[error("no eligible agents remain after applying bans")]
    NoEligibleAgents,
}
