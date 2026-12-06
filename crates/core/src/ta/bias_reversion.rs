//! Bias-reversion operator (Wilder-smoothed bias subtracted from open, then SMA-smoothed).

use crate::CoreResult;

use super::averages::{Rma, Sma};
use super::validate_finite;

#[derive(Debug, Clone)]
pub struct BiasReversion {
    smoother: Rma,
    average: Sma,
}

impl BiasReversion {
    pub fn new(period: usize) -> CoreResult<Self> {
        Ok(Self {
            smoother: Rma::new(period)?,
            average: Sma::new(period)?,
        })
    }

    pub fn step(&mut self, open: f64, bias: f64) -> CoreResult<f64> {
        validate_finite("bias reversion open", open)?;
        validate_finite("bias reversion bias", bias)?;
        let smoothed = self.smoother.step(bias)?;
        self.average.step(open - smoothed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bias_reversion_matches_canonical_values() {
        let mut br = BiasReversion::new(3).unwrap();
        let actual = [
            br.step(10.0, 1.0).unwrap(),
            br.step(12.0, 2.0).unwrap(),
            br.step(15.0, 4.0).unwrap(),
        ];
        for (a, e) in actual
            .iter()
            .zip([9.0, 9.833333333333334, 10.814814814814813])
        {
            assert!((a - e).abs() <= 1e-12);
        }
    }
}
