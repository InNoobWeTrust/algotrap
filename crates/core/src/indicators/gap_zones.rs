//! Pure-Rust extraction of recent qualifying ATR gap zones strictly before decision time.

use serde::{Deserialize, Serialize};

use crate::model::{GapDirection, Kline};

use super::graph::IndicatorRow;

/// One raw qualifying ATR gap zone with full candle geometry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GapZoneRecord {
    pub time_ms: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
    pub body_bottom: f64,
    pub body_top: f64,
    pub body_ratio: Option<f64>,
    pub direction: GapDirection,
}

/// Returns up to `max_zones` most recent qualifying gap zones with `time < decision_time_ms`,
/// ordered oldest-first.
pub fn extract_recent_gap_zones(
    klines: &[Kline],
    rows: &[IndicatorRow],
    decision_time_ms: i64,
    max_zones: usize,
) -> Vec<GapZoneRecord> {
    if max_zones == 0 {
        return Vec::new();
    }
    let mut zones: Vec<GapZoneRecord> = klines
        .iter()
        .zip(rows)
        .rev()
        .filter(|(kline, row)| row.gap_qualifies && kline.time < decision_time_ms)
        .filter_map(|(kline, row)| {
            Some(GapZoneRecord {
                time_ms: kline.time,
                open: kline.open,
                high: kline.high,
                low: kline.low,
                close: kline.close,
                volume: kline.volume,
                body_bottom: row.gap_body_bottom?,
                body_top: row.gap_body_top?,
                body_ratio: row.body_ratio,
                direction: row.gap_direction?,
            })
        })
        .take(max_zones)
        .collect();
    zones.reverse();
    zones
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(time: i64, qualifies: bool) -> (Kline, IndicatorRow) {
        (
            Kline {
                open: 100.0,
                high: 110.0,
                low: 99.0,
                close: 108.0,
                volume: 100.0,
                time,
                adjclose: None,
            },
            IndicatorRow {
                body_ratio: Some(0.72),
                gap_qualifies: qualifies,
                gap_body_bottom: qualifies.then_some(100.0),
                gap_body_top: qualifies.then_some(108.0),
                gap_direction: qualifies.then_some(GapDirection::Bullish),
                ..Default::default()
            },
        )
    }

    #[test]
    fn excludes_decision_bar_limits_to_max_and_keeps_oldest_first_order() {
        let items = [
            bar(1000, true),
            bar(2000, false),
            bar(3000, true),
            bar(4000, true),
            bar(5000, true),
        ];
        let klines: Vec<_> = items.iter().map(|(k, _)| *k).collect();
        let rows: Vec<_> = items.iter().map(|(_, r)| r.clone()).collect();

        let zones = extract_recent_gap_zones(&klines, &rows, 5000, 2);
        assert_eq!(zones.len(), 2);
        assert_eq!(zones[0].time_ms, 3000);
        assert_eq!(zones[1].time_ms, 4000);
    }
}
