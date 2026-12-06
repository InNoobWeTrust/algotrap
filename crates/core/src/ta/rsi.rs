//! Wilder RSI and Reverse-RSI operators.

use crate::{CoreError, CoreResult};

use super::averages::Rma;
use super::{validate_finite, validate_output, validate_period};

const RSI_NEUTRAL: f64 = 50.0;
const RSI_MAXIMUM: f64 = 100.0;

/// Wilder Relative Strength Index.
#[derive(Debug, Clone)]
pub struct Rsi {
    previous: Option<f64>,
    gains: Rma,
    losses: Rma,
}

impl Rsi {
    pub fn new(period: usize) -> CoreResult<Self> {
        Ok(Self {
            previous: None,
            gains: Rma::new(period)?,
            losses: Rma::new(period)?,
        })
    }

    pub fn step(&mut self, input: f64) -> CoreResult<f64> {
        validate_finite("RSI input", input)?;
        let diff = self.previous.map_or(0.0, |prev| input - prev);
        let gain = self.gains.step(diff.max(0.0))?;
        let loss = self.losses.step((-diff).max(0.0))?;
        let output = if loss == 0.0 && gain == 0.0 {
            RSI_NEUTRAL
        } else if loss == 0.0 {
            RSI_MAXIMUM
        } else {
            RSI_MAXIMUM - RSI_MAXIMUM / (1.0 + gain / loss)
        };
        validate_output("RSI", output)?;
        self.previous = Some(input);
        Ok(output)
    }
}

/// Price projected to reach a target RSI level (`0 < target < 100`).
#[derive(Debug, Clone)]
pub struct ReverseRsi {
    period: usize,
    target: f64,
    previous: Option<f64>,
    gains: Rma,
    losses: Rma,
}

impl ReverseRsi {
    pub fn new(period: usize, target: f64) -> CoreResult<Self> {
        validate_period(period)?;
        validate_finite("reverse RSI target", target)?;
        if !(0.0 < target && target < RSI_MAXIMUM) {
            return Err(CoreError::Validation(
                "reverse RSI target must be strictly between 0 and 100".into(),
            ));
        }
        Ok(Self {
            period,
            target,
            previous: None,
            gains: Rma::new(period)?,
            losses: Rma::new(period)?,
        })
    }

    pub fn step(&mut self, input: f64) -> CoreResult<f64> {
        validate_finite("reverse RSI input", input)?;
        let diff = self.previous.map_or(0.0, |prev| input - prev);
        let gain = self.gains.step(diff.max(0.0))?;
        let loss = self.losses.step((-diff).max(0.0))?;
        let target_ratio = self.target / (RSI_MAXIMUM - self.target);
        let reverse_ratio = (RSI_MAXIMUM - self.target) / self.target;
        let change = (self.period - 1) as f64 * (loss * target_ratio - gain);
        let raw = if change >= 0.0 {
            input + change
        } else {
            input + change * reverse_ratio
        };
        let output = validate_output("reverse RSI", raw)?;
        self.previous = Some(input);
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() <= 1e-12);
    }

    #[test]
    fn rsi_and_reverse_rsi_match_reference_series() {
        let inputs = [10.0, 10.0, 12.0, 9.0, 9.0, 12.0];
        let rsi_expected = [
            50.0,
            50.0,
            100.0,
            30.769230769230774,
            30.769230769230774,
            72.93233082706766,
        ];
        let rev_expected = [
            10.0,
            10.0,
            10.666666666666666,
            10.11111111111111,
            9.74074074074074,
            10.493827160493828,
        ];

        let mut rsi = Rsi::new(3).unwrap();
        let mut rev = ReverseRsi::new(3, 50.0).unwrap();
        for ((&x, &er), &ev) in inputs.iter().zip(&rsi_expected).zip(&rev_expected) {
            assert_close(rsi.step(x).unwrap(), er);
            assert_close(rev.step(x).unwrap(), ev);
        }
    }
}
