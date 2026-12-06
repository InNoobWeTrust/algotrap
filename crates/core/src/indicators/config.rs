//! Indicator names, lookback periods, gap-zone thresholds, and risk profile types.

use crate::{CoreError, CoreResult};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Canonical selectable indicator names shared by MCP tools and chart producers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IndicatorName {
    Atr,
    VolumeSma,
    Ema200,
    BiasReversion,
    NeutralRevrsi,
    BullishRevrsi,
    BearishRevrsi,
    AtrUpperband,
    AtrLowerband,
    Rssi,
    RssiMa,
    StructurePower,
    StructurePowerSma,
    AtrPercent,
    AtrReversionPercent,
    BandReversion,
    Sharpe,
    BodyRatio,
    IsAtrGap,
    Leverage,
}

impl IndicatorName {
    /// All 20 released indicator names.
    pub const ALL: [Self; 20] = [
        Self::Atr,
        Self::VolumeSma,
        Self::Ema200,
        Self::BiasReversion,
        Self::NeutralRevrsi,
        Self::BullishRevrsi,
        Self::BearishRevrsi,
        Self::AtrUpperband,
        Self::AtrLowerband,
        Self::Rssi,
        Self::RssiMa,
        Self::StructurePower,
        Self::StructurePowerSma,
        Self::AtrPercent,
        Self::AtrReversionPercent,
        Self::BandReversion,
        Self::Sharpe,
        Self::BodyRatio,
        Self::IsAtrGap,
        Self::Leverage,
    ];

    /// Focused core subset used when `bingx_futures_indicators` is called without `indicators`.
    pub const CORE_DEFAULT: [Self; 6] = [
        Self::Ema200,
        Self::Atr,
        Self::AtrPercent,
        Self::Rssi,
        Self::StructurePower,
        Self::VolumeSma,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Atr => "atr",
            Self::VolumeSma => "volume_sma",
            Self::Ema200 => "ema200",
            Self::BiasReversion => "bias_reversion",
            Self::NeutralRevrsi => "neutral_revrsi",
            Self::BullishRevrsi => "bullish_revrsi",
            Self::BearishRevrsi => "bearish_revrsi",
            Self::AtrUpperband => "atr_upperband",
            Self::AtrLowerband => "atr_lowerband",
            Self::Rssi => "rssi",
            Self::RssiMa => "rssi_ma",
            Self::StructurePower => "structure_power",
            Self::StructurePowerSma => "structure_power_sma",
            Self::AtrPercent => "atr_percent",
            Self::AtrReversionPercent => "atr_reversion_percent",
            Self::BandReversion => "band_reversion",
            Self::Sharpe => "sharpe",
            Self::BodyRatio => "body_ratio",
            Self::IsAtrGap => "is_atr_gap",
            Self::Leverage => "leverage",
        }
    }
}

/// Indicator lookback windows with canonical defaults and validation bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct IndicatorPeriods {
    /// Volume EMA lookback (emitted as `volume_sma`).
    #[schemars(range(min = 1, max = 500))]
    pub volume_ema: usize,
    /// EMA lookback (emitted as `ema200`).
    #[schemars(range(min = 10, max = 500))]
    pub ema: usize,
    /// RSSI Wilder lookback.
    #[schemars(range(min = 2, max = 100))]
    pub rsi: usize,
    /// EMA smoothing over `rssi`.
    #[schemars(range(min = 2, max = 100))]
    pub rsi_smooth: usize,
    /// Reverse-RSI lookback.
    #[schemars(range(min = 2, max = 100))]
    pub reverse_rsi: usize,
    /// ATR Wilder lookback.
    #[schemars(range(min = 5, max = 200))]
    pub atr: usize,
    /// Bias-reversion lookback.
    #[schemars(range(min = 2, max = 100))]
    pub bias: usize,
    /// Structure-power Wilder lookback.
    #[schemars(range(min = 2, max = 100))]
    pub structure: usize,
    /// Structure-power SMA smoothing lookback.
    #[schemars(range(min = 2, max = 100))]
    pub structure_sma: usize,
    /// Rolling Sharpe lookback.
    #[schemars(range(min = 10, max = 500))]
    pub sharpe: usize,
}

impl Default for IndicatorPeriods {
    fn default() -> Self {
        Self {
            volume_ema: 20,
            ema: 200,
            rsi: 14,
            rsi_smooth: 9,
            reverse_rsi: 14,
            atr: 42,
            bias: 9,
            structure: 9,
            structure_sma: 16,
            sharpe: 200,
        }
    }
}

impl IndicatorPeriods {
    pub fn validate(&self) -> CoreResult<()> {
        for (name, val, min, max) in [
            ("volume_ema", self.volume_ema, 1, 500),
            ("ema", self.ema, 10, 500),
            ("rsi", self.rsi, 2, 100),
            ("rsi_smooth", self.rsi_smooth, 2, 100),
            ("reverse_rsi", self.reverse_rsi, 2, 100),
            ("atr", self.atr, 5, 200),
            ("bias", self.bias, 2, 100),
            ("structure", self.structure, 2, 100),
            ("structure_sma", self.structure_sma, 2, 100),
            ("sharpe", self.sharpe, 10, 500),
        ] {
            if !(min..=max).contains(&val) {
                return Err(CoreError::InvalidPeriod(format!(
                    "periods.{name} must be between {min} and {max}, got {val}"
                )));
            }
        }
        Ok(())
    }
}

/// Gap-zone qualification thresholds and maximum retained zones.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct GapZoneConfig {
    /// Maximum number of prior gap zones returned (1..=32).
    #[schemars(range(min = 1, max = 32))]
    pub max_zones: usize,
    /// Minimum candle body ratio in `[0.0, 1.0]`.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub body_ratio_threshold: f64,
    /// ATR multiplier for upper/lower bands and band reversion (`0.5..=5.0`).
    #[schemars(range(min = 0.5, max = 5.0))]
    pub atr_band_multiplier: f64,
    /// ATR multiplier for gap qualification (`0.5..=5.0`).
    #[schemars(range(min = 0.5, max = 5.0))]
    pub atr_gap_multiplier: f64,
}

impl Default for GapZoneConfig {
    fn default() -> Self {
        Self {
            max_zones: 16,
            body_ratio_threshold: 0.618,
            atr_band_multiplier: 1.618,
            atr_gap_multiplier: 1.0,
        }
    }
}

impl GapZoneConfig {
    pub fn validate(&self) -> CoreResult<()> {
        if !(1..=32).contains(&self.max_zones) {
            return Err(CoreError::Validation(
                "gap_zones.max_zones must be between 1 and 32".into(),
            ));
        }
        if !self.body_ratio_threshold.is_finite()
            || !(0.0..=1.0).contains(&self.body_ratio_threshold)
        {
            return Err(CoreError::Validation(
                "gap_zones.body_ratio_threshold must be in [0.0, 1.0]".into(),
            ));
        }
        for (name, val) in [
            ("atr_band_multiplier", self.atr_band_multiplier),
            ("atr_gap_multiplier", self.atr_gap_multiplier),
        ] {
            if !val.is_finite() || !(0.5..=5.0).contains(&val) {
                return Err(CoreError::Validation(format!(
                    "gap_zones.{name} must be in [0.5, 5.0]"
                )));
            }
        }
        Ok(())
    }
}

/// Optional ticker stop-loss and tolerance parameters for `leverage` computation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RiskProfile {
    pub sl_percent: f64,
    pub tol_percent: f64,
}

impl RiskProfile {
    pub fn new(sl_percent: f64, tol_percent: f64) -> CoreResult<Self> {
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
            sl_percent,
            tol_percent,
        })
    }

    pub fn leverage(&self, open: f64, atr: f64) -> Option<f64> {
        if !open.is_finite() || !atr.is_finite() || atr == 0.0 {
            return None;
        }
        let val = (self.sl_percent / (1.0 + self.tol_percent)) * open / atr;
        val.is_finite().then_some(val)
    }
}
