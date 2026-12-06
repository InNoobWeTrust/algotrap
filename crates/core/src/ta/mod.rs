//! Synchronous technical-analysis operators and Plum Blossom I-Ching casting.

pub mod averages;
pub mod bands;
pub mod bias_reversion;
pub mod candle;
pub mod gap_candidate;
pub mod iching;
pub mod rsi;
pub mod sharpe;

use crate::{CoreError, CoreResult};

pub(crate) fn validate_period(period: usize) -> CoreResult<()> {
    if period == 0 {
        Err(CoreError::InvalidPeriod(
            "period must be greater than zero".into(),
        ))
    } else {
        Ok(())
    }
}

pub(crate) fn validate_finite(name: &str, value: f64) -> CoreResult<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(CoreError::Validation(format!("{name} must be finite")))
    }
}

pub(crate) fn validate_output(name: &str, value: f64) -> CoreResult<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(CoreError::Computation(format!(
            "{name} produced a non-finite value"
        )))
    }
}

pub(crate) fn validate_multiplier(name: &str, value: f64) -> CoreResult<f64> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(CoreError::Validation(format!(
            "{name} must be finite and strictly positive"
        )))
    }
}

/// Computes ATR percent with zero-open edge guard.
pub fn atr_percent(atr: f64, open: f64) -> f64 {
    if open == 0.0 { 0.0 } else { atr / open }
}
