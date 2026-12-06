//! Domain error types for `algotrap-core`.

use thiserror::Error;

/// Unified error type across core models, TA operators, exchange calls, and indicator calculation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    #[error("validation error: {0}")]
    Validation(String),
    #[error("invalid period: {0}")]
    InvalidPeriod(String),
    #[error("computation error: {0}")]
    Computation(String),
    #[error("exchange error: {0}")]
    Exchange(String),
}

/// Convenience result alias for `algotrap-core`.
pub type CoreResult<T> = Result<T, CoreError>;
