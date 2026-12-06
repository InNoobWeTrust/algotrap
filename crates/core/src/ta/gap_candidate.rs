//! Scalar gap-candidate facts for one closed candle.

use crate::model::GapDirection;
use crate::{CoreError, CoreResult};

use super::validate_finite;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GapCandidateInput {
    pub open: f64,
    pub close: f64,
    pub is_atr_gap: bool,
    pub body_ratio: f64,
    pub body_ratio_threshold: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GapCandidateFacts {
    pub qualifies: bool,
    pub body_bottom: Option<f64>,
    pub body_top: Option<f64>,
    pub direction: Option<GapDirection>,
}

/// Evaluates whether one candle qualifies as an ATR gap zone (`is_atr_gap && body_ratio >= threshold`).
pub fn gap_candidate_facts(input: GapCandidateInput) -> CoreResult<GapCandidateFacts> {
    validate_finite("gap candidate open", input.open)?;
    validate_finite("gap candidate close", input.close)?;
    validate_finite("gap candidate body_ratio", input.body_ratio)?;
    validate_finite(
        "gap candidate body_ratio_threshold",
        input.body_ratio_threshold,
    )?;
    if !(0.0..=1.0).contains(&input.body_ratio_threshold) {
        return Err(CoreError::Validation(
            "gap candidate body_ratio_threshold must be in [0.0, 1.0]".into(),
        ));
    }

    if !(input.is_atr_gap && input.body_ratio >= input.body_ratio_threshold) {
        return Ok(GapCandidateFacts {
            qualifies: false,
            body_bottom: None,
            body_top: None,
            direction: None,
        });
    }

    let direction = if input.close > input.open {
        GapDirection::Bullish
    } else if input.close < input.open {
        GapDirection::Bearish
    } else {
        GapDirection::Flat
    };

    Ok(GapCandidateFacts {
        qualifies: true,
        body_bottom: Some(input.open.min(input.close)),
        body_top: Some(input.open.max(input.close)),
        direction: Some(direction),
    })
}
