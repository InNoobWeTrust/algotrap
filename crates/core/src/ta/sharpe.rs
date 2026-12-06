//! Rolling Sharpe deviation ratio.

use std::collections::VecDeque;

use crate::CoreResult;

use super::averages::Sma;
use super::{validate_finite, validate_output, validate_period};

#[derive(Debug, Clone)]
pub struct Sharpe {
    period: usize,
    close_sma: Sma,
    deviations: VecDeque<f64>,
}

impl Sharpe {
    pub fn new(period: usize) -> CoreResult<Self> {
        validate_period(period)?;
        Ok(Self {
            period,
            close_sma: Sma::new(period)?,
            deviations: VecDeque::with_capacity(period),
        })
    }

    pub fn step(&mut self, close: f64) -> CoreResult<f64> {
        validate_finite("Sharpe close", close)?;
        let sma = self.close_sma.step(close)?;
        let deviation = close - sma;
        if self.deviations.len() == self.period {
            self.deviations.pop_front();
        }
        self.deviations.push_back(deviation);

        let closes = self.close_sma.window();
        let output = if closes.len() < 2 {
            0.0
        } else {
            let mean = closes.iter().sum::<f64>() / closes.len() as f64;
            let stdev = (closes.iter().map(|v| (v - mean).powi(2)).sum::<f64>()
                / (closes.len() - 1) as f64)
                .sqrt();
            if stdev == 0.0 {
                0.0
            } else {
                self.deviations.iter().sum::<f64>() / self.period as f64 / stdev
            }
        };
        validate_output("Sharpe", output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sharpe_matches_canonical_series_without_duplicate_close_window() {
        let mut s = Sharpe::new(3).unwrap();
        let expected = [
            0.0,
            0.2357022603955158,
            0.4728054288446501,
            0.6000991981489789,
        ];
        for (&x, &e) in [1.0, 2.0, 4.0, 8.0].iter().zip(&expected) {
            assert!((s.step(x).unwrap() - e).abs() <= 1e-12);
        }
    }
}
