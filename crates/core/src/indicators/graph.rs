//! Synchronous selective indicator graph computed directly over `&[Kline]`.

use std::collections::HashSet;

use serde_json::{Map, Value, json};

use crate::model::{GapDirection, Kline};
use crate::ta::atr_percent;
use crate::ta::averages::{Ema, Rma, Sma};
use crate::ta::bands::{BandPoint, band_reversion, band_reversion_percent, is_atr_gap};
use crate::ta::bias_reversion::BiasReversion;
use crate::ta::candle::{Atr, bar_bias, body_ratio};
use crate::ta::gap_candidate::{GapCandidateInput, gap_candidate_facts};
use crate::ta::rsi::{ReverseRsi, Rsi};
use crate::ta::sharpe::Sharpe;
use crate::{CoreError, CoreResult};

use super::config::{GapZoneConfig, IndicatorName, IndicatorPeriods, RiskProfile};

/// Calculated indicator values for one candle row.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IndicatorRow {
    pub atr: Option<f64>,
    pub volume_sma: Option<f64>,
    pub ema200: Option<f64>,
    pub bias_reversion: Option<f64>,
    pub neutral_revrsi: Option<f64>,
    pub bullish_revrsi: Option<f64>,
    pub bearish_revrsi: Option<f64>,
    pub atr_upperband: Option<f64>,
    pub atr_lowerband: Option<f64>,
    pub rssi: Option<f64>,
    pub rssi_ma: Option<f64>,
    pub structure_power: Option<f64>,
    pub structure_power_sma: Option<f64>,
    pub structure_power_direction: Option<f64>,
    pub atr_percent: Option<f64>,
    pub atr_reversion_percent: Option<f64>,
    pub band_reversion: Option<f64>,
    pub sharpe: Option<f64>,
    pub body_ratio: Option<f64>,
    pub is_atr_gap: Option<bool>,
    pub leverage: Option<f64>,
    pub gap_qualifies: bool,
    pub gap_body_bottom: Option<f64>,
    pub gap_body_top: Option<f64>,
    pub gap_direction: Option<GapDirection>,
}

impl IndicatorRow {
    /// Serializes only the caller-requested indicator fields into a JSON map.
    pub fn write_subset_to(&self, requested: &[IndicatorName], out: &mut Map<String, Value>) {
        for &name in requested {
            let val = match name {
                IndicatorName::Atr => json!(self.atr),
                IndicatorName::VolumeSma => json!(self.volume_sma),
                IndicatorName::Ema200 => json!(self.ema200),
                IndicatorName::BiasReversion => json!(self.bias_reversion),
                IndicatorName::NeutralRevrsi => json!(self.neutral_revrsi),
                IndicatorName::BullishRevrsi => json!(self.bullish_revrsi),
                IndicatorName::BearishRevrsi => json!(self.bearish_revrsi),
                IndicatorName::AtrUpperband => json!(self.atr_upperband),
                IndicatorName::AtrLowerband => json!(self.atr_lowerband),
                IndicatorName::Rssi => json!(self.rssi),
                IndicatorName::RssiMa => json!(self.rssi_ma),
                IndicatorName::StructurePower => json!(self.structure_power),
                IndicatorName::StructurePowerSma => json!(self.structure_power_sma),
                IndicatorName::AtrPercent => json!(self.atr_percent),
                IndicatorName::AtrReversionPercent => json!(self.atr_reversion_percent),
                IndicatorName::BandReversion => json!(self.band_reversion),
                IndicatorName::Sharpe => json!(self.sharpe),
                IndicatorName::BodyRatio => json!(self.body_ratio),
                IndicatorName::IsAtrGap => json!(self.is_atr_gap),
                IndicatorName::Leverage => json!(self.leverage),
            };
            out.insert(name.as_str().to_owned(), val);
        }
    }
}

/// Computes the requested indicator subset (or all 20 when `requested` is `None`) synchronously.
pub fn compute_indicators(
    klines: &[Kline],
    requested: Option<&[IndicatorName]>,
    periods: &IndicatorPeriods,
    gaps: &GapZoneConfig,
    risk: Option<RiskProfile>,
    compute_gap_candidates: bool,
) -> CoreResult<Vec<IndicatorRow>> {
    periods.validate()?;
    gaps.validate()?;
    if klines.windows(2).any(|pair| pair[0].time > pair[1].time) {
        return Err(CoreError::Validation(
            "klines must be ordered oldest-first (nondecreasing timestamps)".into(),
        ));
    }

    let wanted: HashSet<IndicatorName> = match requested {
        Some(list) => list.iter().copied().collect(),
        None => IndicatorName::ALL.into_iter().collect(),
    };
    let wants = |name: IndicatorName| wanted.contains(&name);

    let wants_band_rev =
        wants(IndicatorName::BandReversion) || wants(IndicatorName::AtrReversionPercent);
    let wants_bias_rev = wants(IndicatorName::BiasReversion) || wants_band_rev;
    let wants_rssi = wants(IndicatorName::Rssi) || wants(IndicatorName::RssiMa);
    let wants_structure =
        wants(IndicatorName::StructurePower) || wants(IndicatorName::StructurePowerSma);
    let wants_bias =
        wants_bias_rev || wants(IndicatorName::NeutralRevrsi) || wants_rssi || wants_structure;
    let wants_atr = wants_band_rev
        || wants(IndicatorName::Atr)
        || wants(IndicatorName::AtrUpperband)
        || wants(IndicatorName::AtrLowerband)
        || wants(IndicatorName::AtrPercent)
        || wants(IndicatorName::IsAtrGap)
        || wants(IndicatorName::Leverage)
        || compute_gap_candidates;
    let wants_body_ratio = wants(IndicatorName::BodyRatio) || compute_gap_candidates;
    let wants_is_gap = wants(IndicatorName::IsAtrGap) || compute_gap_candidates;

    let mut atr_op = wants_atr.then(|| Atr::new(periods.atr)).transpose()?;
    let mut vol_ema_op = wants(IndicatorName::VolumeSma)
        .then(|| Ema::new(periods.volume_ema))
        .transpose()?;
    let mut ema200_op = wants(IndicatorName::Ema200)
        .then(|| Ema::new(periods.ema))
        .transpose()?;
    let mut bias_rev_op = wants_bias_rev
        .then(|| BiasReversion::new(periods.bias))
        .transpose()?;
    let mut neutral_revrsi_op = wants(IndicatorName::NeutralRevrsi)
        .then(|| ReverseRsi::new(periods.reverse_rsi, 50.0))
        .transpose()?;
    let mut bullish_revrsi_op = wants(IndicatorName::BullishRevrsi)
        .then(|| ReverseRsi::new(periods.reverse_rsi, 70.0))
        .transpose()?;
    let mut bearish_revrsi_op = wants(IndicatorName::BearishRevrsi)
        .then(|| ReverseRsi::new(periods.reverse_rsi, 30.0))
        .transpose()?;
    let mut rsi_op = wants_rssi.then(|| Rsi::new(periods.rsi)).transpose()?;
    let mut rsi_ma_op = wants(IndicatorName::RssiMa)
        .then(|| Ema::new(periods.rsi_smooth))
        .transpose()?;
    let mut sp_op = wants_structure
        .then(|| Rma::new(periods.structure))
        .transpose()?;
    let mut sp_sma_op = wants(IndicatorName::StructurePowerSma)
        .then(|| Sma::new(periods.structure_sma))
        .transpose()?;
    let mut sharpe_op = wants(IndicatorName::Sharpe)
        .then(|| Sharpe::new(periods.sharpe))
        .transpose()?;

    let mut rows = Vec::with_capacity(klines.len());
    for kline in klines {
        if !kline.is_finite() {
            return Err(CoreError::Validation(
                "kline OHLCV must contain finite values".into(),
            ));
        }

        let mut row = IndicatorRow::default();
        let bias = if wants_bias {
            Some(bar_bias(kline)?)
        } else {
            None
        };
        let biased_open = bias.map(|b| kline.open + b);

        let atr_val = match atr_op.as_mut() {
            Some(op) => Some(op.step(kline)?),
            None => None,
        };
        if wants(IndicatorName::Atr) {
            row.atr = atr_val;
        }
        if let Some(op) = vol_ema_op.as_mut() {
            row.volume_sma = Some(op.step(kline.volume)?);
        }
        if let Some(op) = ema200_op.as_mut() {
            row.ema200 = Some(op.step(kline.close)?);
        }

        let bias_rev_val = match (bias_rev_op.as_mut(), bias) {
            (Some(op), Some(b)) => Some(op.step(kline.open, b)?),
            _ => None,
        };
        if wants(IndicatorName::BiasReversion) {
            row.bias_reversion = bias_rev_val;
        }
        if let (Some(op), Some(bo)) = (neutral_revrsi_op.as_mut(), biased_open) {
            row.neutral_revrsi = Some(op.step(bo)?);
        }
        if let Some(op) = bullish_revrsi_op.as_mut() {
            row.bullish_revrsi = Some(op.step(kline.high)?);
        }
        if let Some(op) = bearish_revrsi_op.as_mut() {
            row.bearish_revrsi = Some(op.step(kline.low)?);
        }

        if let (Some(op), Some(bo)) = (rsi_op.as_mut(), biased_open) {
            let val = op.step(bo)?;
            if wants(IndicatorName::Rssi) {
                row.rssi = Some(val);
            }
            if let Some(ma) = rsi_ma_op.as_mut() {
                row.rssi_ma = Some(ma.step(val)?);
            }
        }

        if let (Some(op), Some(b)) = (sp_op.as_mut(), bias) {
            let sp = op.step(b)?;
            if wants(IndicatorName::StructurePower) {
                row.structure_power = Some(sp);
            }
            if let Some(sma_op) = sp_sma_op.as_mut() {
                let sp_sma = sma_op.step(sp)?;
                row.structure_power_sma = Some(sp_sma);
                row.structure_power_direction = Some(3.0 * sp - 2.0 * sp_sma);
            }
        }

        if let Some(op) = sharpe_op.as_mut() {
            row.sharpe = Some(op.step(kline.close)?);
        }

        let body_ratio_val = if wants_body_ratio {
            Some(body_ratio(kline)?)
        } else {
            None
        };
        if wants(IndicatorName::BodyRatio) {
            row.body_ratio = body_ratio_val;
        }

        if let (Some(atr), Some(br)) = (atr_val, bias_rev_val) {
            let band_pt = BandPoint {
                open: kline.open,
                atr,
                signal: br,
            };
            if wants(IndicatorName::BandReversion) {
                row.band_reversion = Some(band_reversion(band_pt, gaps.atr_band_multiplier)?);
            }
            if wants(IndicatorName::AtrReversionPercent) {
                row.atr_reversion_percent =
                    Some(band_reversion_percent(band_pt, gaps.atr_band_multiplier)?);
            }
        }

        if let Some(atr) = atr_val {
            if wants(IndicatorName::AtrUpperband) {
                row.atr_upperband = Some(kline.open + atr * gaps.atr_band_multiplier);
            }
            if wants(IndicatorName::AtrLowerband) {
                row.atr_lowerband = Some(kline.open - atr * gaps.atr_band_multiplier);
            }
            if wants(IndicatorName::AtrPercent) {
                row.atr_percent = Some(atr_percent(atr, kline.open));
            }
            if wants(IndicatorName::Leverage) {
                row.leverage = risk.and_then(|r| r.leverage(kline.open, atr));
            }
            if wants_is_gap {
                let gap = is_atr_gap(
                    BandPoint {
                        open: kline.open,
                        atr,
                        signal: kline.close,
                    },
                    gaps.atr_gap_multiplier,
                )?;
                if wants(IndicatorName::IsAtrGap) {
                    row.is_atr_gap = Some(gap);
                }
                if compute_gap_candidates && let Some(br) = body_ratio_val {
                    let facts = gap_candidate_facts(GapCandidateInput {
                        open: kline.open,
                        close: kline.close,
                        is_atr_gap: gap,
                        body_ratio: br,
                        body_ratio_threshold: gaps.body_ratio_threshold,
                    })?;
                    row.gap_qualifies = facts.qualifies;
                    row.gap_body_bottom = facts.body_bottom;
                    row.gap_body_top = facts.body_top;
                    row.gap_direction = facts.direction;
                }
            }
        }

        rows.push(row);
    }

    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_klines() -> Vec<Kline> {
        (0..10)
            .map(|i| Kline {
                open: 100.0 + i as f64,
                high: 105.0 + i as f64,
                low: 98.0 + i as f64,
                close: 103.0 + i as f64,
                volume: 1000.0 + (i as f64) * 50.0,
                time: 1_704_067_200_000 + i * 3_600_000,
                adjclose: None,
            })
            .collect()
    }

    #[test]
    fn selective_subset_matches_full_graph_for_requested_indicators() {
        let klines = sample_klines();
        let periods = IndicatorPeriods::default();
        let gaps = GapZoneConfig::default();
        let risk = RiskProfile::new(0.02, 0.01).unwrap();

        let full = compute_indicators(&klines, None, &periods, &gaps, Some(risk), true).unwrap();
        let subset = compute_indicators(
            &klines,
            Some(&[IndicatorName::Ema200, IndicatorName::Leverage]),
            &periods,
            &gaps,
            Some(risk),
            false,
        )
        .unwrap();

        assert_eq!(full.len(), subset.len());
        for (f, s) in full.iter().zip(&subset) {
            assert_eq!(f.ema200, s.ema200);
            assert_eq!(f.leverage, s.leverage);
            assert_eq!(s.rssi, None);
            assert_eq!(s.sharpe, None);
        }
    }
}
