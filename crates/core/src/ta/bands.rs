//! ATR-band reversion and ATR-gap checks.

use crate::CoreResult;

use super::{validate_finite, validate_multiplier, validate_output};

/// Input for ATR-band calculations at one candle.
#[derive(Debug, Clone, Copy)]
pub struct BandPoint {
    pub open: f64,
    pub atr: f64,
    pub signal: f64,
}

impl BandPoint {
    fn validate(self) -> CoreResult<()> {
        validate_finite("band point open", self.open)?;
        validate_finite("band point ATR", self.atr)?;
        validate_finite("band point signal", self.signal)?;
        Ok(())
    }
}

/// Signed distance outside `[open - atr*multiplier, open + atr*multiplier]`.
pub fn band_reversion(point: BandPoint, multiplier: f64) -> CoreResult<f64> {
    validate_multiplier("band reversion multiplier", multiplier)?;
    point.validate()?;
    let oscillation = point.atr * multiplier;
    let upper = point.open + oscillation;
    let lower = point.open - oscillation;
    let output = if lower <= point.signal && upper >= point.signal {
        0.0
    } else if point.signal - upper > 0.0 {
        point.signal - upper
    } else {
        (point.signal - lower).min(0.0)
    };
    validate_output("band reversion", output)
}

/// Normalized band reversion percentage (`100 * reversion / (atr * multiplier)`).
pub fn band_reversion_percent(point: BandPoint, multiplier: f64) -> CoreResult<f64> {
    let reversion = band_reversion(point, multiplier)?;
    let oscillation = point.atr * multiplier;
    let output = if oscillation == 0.0 {
        0.0
    } else {
        100.0 * reversion / oscillation
    };
    validate_output("band reversion percent", output)
}

/// True when `signal` lies strictly outside `[open - atr*multiplier, open + atr*multiplier]`.
pub fn is_atr_gap(point: BandPoint, multiplier: f64) -> CoreResult<bool> {
    validate_multiplier("ATR gap multiplier", multiplier)?;
    point.validate()?;
    let oscillation = point.atr * multiplier;
    Ok(point.signal > point.open + oscillation || point.signal < point.open - oscillation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_calculations_preserve_boundaries() {
        let p = BandPoint {
            open: 100.0,
            atr: 2.0,
            signal: 105.0,
        };
        assert!((band_reversion(p, 1.618).unwrap() - 1.764).abs() <= 1e-12);
        assert!(!is_atr_gap(BandPoint { signal: 102.0, ..p }, 1.0).unwrap());
        assert!(is_atr_gap(BandPoint { signal: 102.1, ..p }, 1.0).unwrap());
    }
}
