//! Shared conversion from candles + indicators + I-Ching trajectories to flat chart records.

use serde_json::{Map, Value, json};

use crate::model::Kline;
use crate::ta::iching::{enrich_signal, hexagram_meta};

use super::graph::IndicatorRow;
use super::iching::IchingBarRow;

/// Builds clean flat chart JSON records without redundant per-row static colors.
pub fn build_chart_rows(
    klines: &[Kline],
    indicators: &[IndicatorRow],
    iching: &[IchingBarRow],
) -> Vec<Map<String, Value>> {
    klines
        .iter()
        .zip(indicators)
        .zip(iching)
        .map(|((kline, ind), ich)| {
            let mut m = Map::new();
            m.insert("time".into(), json!(kline.time));
            m.insert("open".into(), json!(kline.open));
            m.insert("high".into(), json!(kline.high));
            m.insert("low".into(), json!(kline.low));
            m.insert("close".into(), json!(kline.close));
            m.insert("volume".into(), json!(kline.volume));

            insert_opt(&mut m, "volume_sma", ind.volume_sma);
            insert_opt(&mut m, "ema200", ind.ema200);
            insert_opt(&mut m, "bias_reversion", ind.bias_reversion);
            insert_opt(&mut m, "atr_upperband", ind.atr_upperband);
            insert_opt(&mut m, "atr_lowerband", ind.atr_lowerband);
            insert_opt(&mut m, "neutral_revrsi", ind.neutral_revrsi);
            insert_opt(&mut m, "bullish_revrsi", ind.bullish_revrsi);
            insert_opt(&mut m, "bearish_revrsi", ind.bearish_revrsi);
            insert_opt(&mut m, "structure_power", ind.structure_power);
            insert_opt(&mut m, "structure_power_sma", ind.structure_power_sma);
            insert_opt(
                &mut m,
                "structure_power_direction",
                ind.structure_power_direction,
            );
            insert_opt(&mut m, "atr_percent", ind.atr_percent);
            insert_opt(&mut m, "atr_reversion_percent", ind.atr_reversion_percent);
            insert_opt(&mut m, "leverage", ind.leverage);

            m.insert("iching_open".into(), json!(ich.energy_open));
            m.insert("iching_high".into(), json!(ich.energy_high));
            m.insert("iching_low".into(), json!(ich.energy_low));
            m.insert("iching_close".into(), json!(ich.energy_close));
            m.insert(
                "iching_transformed_close".into(),
                json!(ich.transformed_close),
            );
            m.insert("iching_mutual_high".into(), json!(ich.mutual_high));
            m.insert("iching_mutual_low".into(), json!(ich.mutual_low));
            m.insert("iching_mutual_mean".into(), json!(ich.mutual_mean));

            if let Ok(orig) = hexagram_meta(ich.terminal_cast.original.hexagram()) {
                m.insert("iching_orig_label".into(), json!(orig.short_label()));
            }
            if let Some(trans) = ich.terminal_cast.transformed
                && let Ok(meta) = hexagram_meta(trans.hexagram())
            {
                m.insert("iching_trans_label".into(), json!(meta.short_label()));
            }
            if let Ok(mutual) = hexagram_meta(ich.terminal_cast.mutual.hexagram()) {
                m.insert("iching_mutual_label".into(), json!(mutual.short_label()));
            }
            m.insert("iching_moving_line".into(), json!(ich.moving_line));
            if let Ok(reading) = enrich_signal(ich.terminal_cast)
                && let Some(ti_yong) = reading.ti_yong
            {
                m.insert("iching_ti_yong".into(), json!(ti_yong.chart_summary));
            }
            m
        })
        .collect()
}

fn insert_opt(map: &mut Map<String, Value>, key: &str, value: Option<f64>) {
    map.insert(key.into(), json!(value));
}
