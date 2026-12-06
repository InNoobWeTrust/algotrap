//! Candle-level operators: ATR, bar bias, and body ratio.

use crate::CoreResult;
use crate::model::Kline;

use super::averages::Rma;
use super::{validate_finite, validate_output};

/// Average True Range using Wilder smoothing (`Rma`).
#[derive(Debug, Clone)]
pub struct Atr {
    previous_close: Option<f64>,
    smoother: Rma,
}

impl Atr {
    pub fn new(period: usize) -> CoreResult<Self> {
        Ok(Self {
            previous_close: None,
            smoother: Rma::new(period)?,
        })
    }

    pub fn step(&mut self, kline: &Kline) -> CoreResult<f64> {
        validate_kline(kline)?;
        let prev = self.previous_close.unwrap_or(kline.close);
        let tr = (kline.high - kline.low)
            .max((kline.high - prev).abs())
            .max((kline.low - prev).abs());
        validate_output("ATR true range", tr)?;
        let atr = self.smoother.step(tr)?;
        self.previous_close = Some(kline.close);
        Ok(atr)
    }
}

/// Signed intra-bar bias: `(close - open) + (high - open) - (open - low)`.
pub fn bar_bias(kline: &Kline) -> CoreResult<f64> {
    validate_kline(kline)?;
    validate_output(
        "OHLC bar bias",
        (kline.close - kline.open) + (kline.high - kline.open) - (kline.open - kline.low),
    )
}

/// Candle body-to-range ratio (`|close - open| / (high - low)`), or 0.0 when range is 0.
pub fn body_ratio(kline: &Kline) -> CoreResult<f64> {
    validate_kline(kline)?;
    let range = kline.high - kline.low;
    let ratio = if range == 0.0 {
        0.0
    } else {
        (kline.close - kline.open).abs() / range
    };
    validate_output("OHLC body ratio", ratio)
}

fn validate_kline(kline: &Kline) -> CoreResult<()> {
    for (name, value) in [
        ("open", kline.open),
        ("high", kline.high),
        ("low", kline.low),
        ("close", kline.close),
        ("volume", kline.volume),
    ] {
        validate_finite(name, value)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candle_operators_match_formulas_and_guard_nan() {
        let k = Kline {
            open: 10.0,
            high: 14.0,
            low: 9.0,
            close: 13.0,
            volume: 1.0,
            time: 1,
            adjclose: None,
        };
        let mut atr = Atr::new(3).unwrap();
        assert_eq!(atr.step(&k).unwrap(), 5.0);
        assert_eq!(bar_bias(&k).unwrap(), 6.0);
        assert_eq!(body_ratio(&k).unwrap(), 0.6);

        let bad = Kline {
            open: f64::NAN,
            ..k
        };
        assert!(atr.step(&bad).is_err());
        assert_eq!(atr.step(&k).unwrap(), 5.0);
    }
}
