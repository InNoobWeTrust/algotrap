//! Core market domain types: candles, timeframes, ticker risk profiles, and gap direction.

mod kline;
mod timeframe;

pub use kline::Kline;
pub use timeframe::Timeframe;

use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Candle-body direction for a qualifying gap zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GapDirection {
    Bullish,
    Bearish,
    Flat,
}

/// Validated ticker symbol with optional stop-loss and tolerance risk profile.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedTicker {
    symbol: String,
    sl_percent: f64,
    tol_percent: f64,
}

impl ValidatedTicker {
    /// Validates ticker symbol syntax and `[0.0, 1.0]` risk bounds.
    pub fn new(raw: &str, sl_percent: f64, tol_percent: f64) -> CoreResult<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.len() > 32 || trimmed.contains("..") {
            return Err(CoreError::Validation(
                "Ticker must be 1..=32 non-empty characters without '..'".into(),
            ));
        }
        if !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        {
            return Err(CoreError::Validation(
                "Ticker must contain only ASCII alphanumeric, '.', '_', or '-'".into(),
            ));
        }
        if !sl_percent.is_finite() || !(0.0..=1.0).contains(&sl_percent) {
            return Err(CoreError::Validation(
                "sl_percent must be finite and in [0.0, 1.0]".into(),
            ));
        }
        if !tol_percent.is_finite() || !(0.0..=1.0).contains(&tol_percent) {
            return Err(CoreError::Validation(
                "tol_percent must be finite and in [0.0, 1.0]".into(),
            ));
        }
        Ok(Self {
            symbol: trimmed.to_ascii_uppercase(),
            sl_percent,
            tol_percent,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.symbol
    }

    pub fn risk_percentages(&self) -> (f64, f64) {
        (self.sl_percent, self.tol_percent)
    }
}
