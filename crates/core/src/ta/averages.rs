//! Moving-average operators: SMA, EMA, and Wilder RMA.

use std::collections::VecDeque;

use crate::CoreResult;

use super::{validate_finite, validate_output, validate_period};

/// Simple moving average over a rolling window (emits from bar 0 using partial window).
#[derive(Debug, Clone)]
pub struct Sma {
    period: usize,
    values: VecDeque<f64>,
}

impl Sma {
    pub fn new(period: usize) -> CoreResult<Self> {
        validate_period(period)?;
        Ok(Self {
            period,
            values: VecDeque::with_capacity(period),
        })
    }

    pub fn step(&mut self, input: f64) -> CoreResult<f64> {
        validate_finite("SMA input", input)?;
        let len = self.values.len();
        let at_capacity = len == self.period;
        let retained_sum: f64 = if at_capacity {
            self.values.iter().skip(1).sum()
        } else {
            self.values.iter().sum()
        };
        let count = if at_capacity { self.period } else { len + 1 };
        let output = validate_output("SMA", (retained_sum + input) / count as f64)?;
        if at_capacity {
            self.values.pop_front();
        }
        self.values.push_back(input);
        Ok(output)
    }

    pub fn window(&self) -> &VecDeque<f64> {
        &self.values
    }
}

/// Exponential moving average (`alpha = 2 / (period + 1)`).
#[derive(Debug, Clone)]
pub struct Ema {
    alpha: f64,
    previous: Option<f64>,
}

impl Ema {
    pub fn new(period: usize) -> CoreResult<Self> {
        validate_period(period)?;
        Ok(Self {
            alpha: 2.0 / (period as f64 + 1.0),
            previous: None,
        })
    }

    pub fn step(&mut self, input: f64) -> CoreResult<f64> {
        validate_finite("EMA input", input)?;
        let next = self
            .previous
            .map_or(input, |prev| (1.0 - self.alpha) * prev + self.alpha * input);
        let output = validate_output("EMA", next)?;
        self.previous = Some(output);
        Ok(output)
    }
}

/// Wilder moving average (`alpha = 1 / period`).
#[derive(Debug, Clone)]
pub struct Rma {
    alpha: f64,
    previous: Option<f64>,
}

impl Rma {
    pub fn new(period: usize) -> CoreResult<Self> {
        validate_period(period)?;
        Ok(Self {
            alpha: 1.0 / period as f64,
            previous: None,
        })
    }

    pub fn step(&mut self, input: f64) -> CoreResult<f64> {
        validate_finite("RMA input", input)?;
        let next = self
            .previous
            .map_or(input, |prev| (1.0 - self.alpha) * prev + self.alpha * input);
        let output = validate_output("RMA", next)?;
        self.previous = Some(output);
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() <= 1e-12,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn moving_averages_match_canonical_series_and_preserve_state_on_error() {
        let inputs = [1.0, 2.0, 4.0, 8.0];
        let mut s = Sma::new(3).unwrap();
        let mut e = Ema::new(3).unwrap();
        let mut r = Rma::new(3).unwrap();
        for ((&x, &es), (&ee, &er)) in inputs
            .iter()
            .zip(&[1.0, 1.5, 2.3333333333333335, 4.666666666666667])
            .zip([1.0, 1.5, 2.75, 5.375].iter().zip(&[
                1.0,
                1.3333333333333333,
                2.2222222222222223,
                4.148148148148148,
            ]))
        {
            assert_close(s.step(x).unwrap(), es);
            assert_close(e.step(x).unwrap(), ee);
            assert_close(r.step(x).unwrap(), er);
        }

        let mut clean = Sma::new(2).unwrap();
        let mut retry = Sma::new(2).unwrap();
        clean.step(1.0).unwrap();
        retry.step(1.0).unwrap();
        assert!(retry.step(f64::NAN).is_err());
        assert_close(retry.step(2.0).unwrap(), clean.step(2.0).unwrap());
    }
}
