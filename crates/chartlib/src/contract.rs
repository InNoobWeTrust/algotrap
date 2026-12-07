use algotrap_core::CoreError;
use algotrap_core::indicators::GapZoneRecord;
use algotrap_core::ta::iching::{IchingForecastBar, enrich_signal, hexagram_meta};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::ChartContractError;

pub const REGISTRY_SCHEMA_VERSION: u32 = 1;
pub const FIXED_DOCUMENT_SCHEMA_VERSION: u32 = 1;

/// Flat per-candle JSON record consumed by the chart template.
pub type ChartRecord = Map<String, Value>;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DatasetKey {
    pub ticker: String,
    pub timeframe: String,
}

impl DatasetKey {
    #[must_use]
    pub fn new(ticker: impl Into<String>, timeframe: impl Into<String>) -> Self {
        Self {
            ticker: ticker.into(),
            timeframe: timeframe.into(),
        }
    }
}

/// Pane-3 forecast bar at a scheduled future open timestamp (Unix ms).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ForecastRecord {
    pub time: i64,
    pub original: f64,
    pub transformed: f64,
    pub mutual_high: f64,
    pub mutual_low: f64,
    pub mutual_mean: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orig_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trans_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mutual_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moving_line: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ti_yong: Option<String>,
}

/// Converts materialized core `IchingForecastBar` entries into chart `ForecastRecord` items.
pub fn forecast_records_from_bars(
    bars: &[IchingForecastBar],
) -> Result<Vec<ForecastRecord>, CoreError> {
    bars.iter()
        .map(|bar| {
            let pane = bar.rendered_pane3_values();
            let terminal = bar.trajectory.terminal_cast;
            let orig_label = Some(hexagram_meta(terminal.original.hexagram())?.short_label());
            let trans_label = terminal
                .transformed
                .map(|h| hexagram_meta(h.hexagram()).map(|m| m.short_label()))
                .transpose()?;
            let mutual_label = Some(hexagram_meta(terminal.mutual.hexagram())?.short_label());
            let ti_yong = enrich_signal(terminal)?.ti_yong.map(|ty| ty.chart_summary);
            Ok(ForecastRecord {
                time: bar.bar_open_ms,
                original: pane.original,
                transformed: pane.transformed,
                mutual_high: pane.mutual_high,
                mutual_low: pane.mutual_low,
                mutual_mean: pane.mutual_mean,
                orig_label,
                trans_label,
                mutual_label,
                moving_line: bar.trajectory.moving_line,
                ti_yong,
            })
        })
        .collect()
}

/// One ticker/timeframe payload supplied to the canonical template.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InteractiveDataset {
    pub key: DatasetKey,
    pub display_symbol: String,
    pub records: Vec<ChartRecord>,
    pub gap_zones: Vec<GapZoneRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forecast: Option<Vec<ForecastRecord>>,
}

impl InteractiveDataset {
    /// Serializes this dataset into the JSON shape expected by `interactive.html`.
    pub fn to_timeframe_payload(&self) -> Result<Value, ChartContractError> {
        let mut map = Map::new();
        map.insert(
            "candles".into(),
            serde_json::to_value(&self.records).map_err(ChartContractError::json)?,
        );
        map.insert(
            "gapZones".into(),
            serde_json::to_value(&self.gap_zones).map_err(ChartContractError::json)?,
        );
        if let Some(forecast) = &self.forecast {
            map.insert(
                "forecast".into(),
                serde_json::to_value(forecast).map_err(ChartContractError::json)?,
            );
        }
        Ok(Value::Object(map))
    }
}

/// Metadata consumed by the template ticker picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryEntryMeta {
    pub symbol: String,
    pub sl_percent: Option<String>,
    pub tol_percent: Option<String>,
    pub default_tf: String,
}

/// Ticker and timeframe registries injected into the interactive template.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartRegistry {
    pub schema_version: u32,
    pub tickers: Value,
    pub chart_tfs: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentKind {
    FixedDocument,
}

/// Standalone fixed chart rendered through the shared template.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixedChartDocument {
    pub schema_version: u32,
    pub kind: DocumentKind,
    pub title: String,
    pub subtitle: Option<String>,
    pub sl_percent: Option<String>,
    pub tol_percent: Option<String>,
    pub dataset: InteractiveDataset,
}

/// Validates essential dataset invariants (non-empty, strictly increasing numeric `time`, valid gaps).
pub fn validate_interactive_dataset(
    dataset: &InteractiveDataset,
) -> Result<(), ChartContractError> {
    validate_non_empty("ticker", &dataset.key.ticker)?;
    validate_non_empty("timeframe", &dataset.key.timeframe)?;
    validate_non_empty("display_symbol", &dataset.display_symbol)?;
    if dataset.records.is_empty() {
        return Err(ChartContractError::EmptyDataset);
    }

    let mut previous = None;
    for (index, record) in dataset.records.iter().enumerate() {
        let time = record_time_ms(record).ok_or(ChartContractError::InvalidRecordTime { index })?;
        if let Some(prev) = previous
            && time <= prev
        {
            return Err(ChartContractError::NonIncreasingTimestamp {
                index,
                previous: prev,
                current: time,
            });
        }
        previous = Some(time);
    }

    for (index, zone) in dataset.gap_zones.iter().enumerate() {
        if !zone.body_bottom.is_finite()
            || !zone.body_top.is_finite()
            || zone.body_bottom > zone.body_top
        {
            return Err(ChartContractError::InvalidGapBounds { index });
        }
    }

    if let Some(forecast) = &dataset.forecast {
        let last_candle_time = previous.ok_or(ChartContractError::EmptyDataset)?;
        let mut prev_fc = None;
        for (index, item) in forecast.iter().enumerate() {
            if !item.original.is_finite()
                || !item.transformed.is_finite()
                || !item.mutual_high.is_finite()
                || !item.mutual_low.is_finite()
                || !item.mutual_mean.is_finite()
            {
                return Err(ChartContractError::InvalidForecastValue { index });
            }
            if index == 0 && item.time <= last_candle_time {
                return Err(ChartContractError::ForecastPrecedesCandles {
                    index,
                    time: item.time,
                    last_candle_time,
                });
            }
            if let Some(prev) = prev_fc
                && item.time <= prev
            {
                return Err(ChartContractError::NonIncreasingTimestamp {
                    index,
                    previous: prev,
                    current: item.time,
                });
            }
            prev_fc = Some(item.time);
        }
    }
    Ok(())
}

/// Validates a fixed document before embedding in the template.
pub fn validate_fixed_document(document: &FixedChartDocument) -> Result<(), ChartContractError> {
    if document.schema_version != FIXED_DOCUMENT_SCHEMA_VERSION {
        return Err(ChartContractError::UnsupportedVersion {
            found: document.schema_version,
            supported: FIXED_DOCUMENT_SCHEMA_VERSION,
        });
    }
    validate_non_empty("title", &document.title)?;
    validate_interactive_dataset(&document.dataset)
}

pub(crate) fn validate_registry(registry: &ChartRegistry) -> Result<(), ChartContractError> {
    if registry.schema_version != REGISTRY_SCHEMA_VERSION {
        return Err(ChartContractError::UnsupportedVersion {
            found: registry.schema_version,
            supported: REGISTRY_SCHEMA_VERSION,
        });
    }
    if registry.tickers.as_array().is_none_or(Vec::is_empty)
        || registry.chart_tfs.as_array().is_none_or(Vec::is_empty)
    {
        return Err(ChartContractError::EmptyRegistry);
    }
    Ok(())
}

fn record_time_ms(record: &ChartRecord) -> Option<i64> {
    record.get("time").and_then(|value| {
        value.as_i64().or_else(|| {
            let f = value.as_f64()?;
            (f.is_finite() && f.fract() == 0.0).then_some(f as i64)
        })
    })
}

fn validate_non_empty(field: &'static str, value: &str) -> Result<(), ChartContractError> {
    if value.trim().is_empty() {
        return Err(ChartContractError::InvalidIdentity { field });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use algotrap_core::model::GapDirection;

    fn record(time: i64) -> ChartRecord {
        Map::from_iter([(String::from("time"), Value::from(time))])
    }

    #[test]
    fn dataset_validation_requires_numeric_time_and_increasing_timestamps() {
        let missing_time = InteractiveDataset {
            key: DatasetKey::new("BTC-USDT", "4h"),
            display_symbol: "BingX:BTC-USDT".into(),
            records: vec![Map::from_iter([(
                String::from("time_ms"),
                Value::from(1000),
            )])],
            gap_zones: vec![],
            forecast: None,
        };
        assert!(matches!(
            validate_interactive_dataset(&missing_time),
            Err(ChartContractError::InvalidRecordTime { index: 0 })
        ));

        let non_inc = InteractiveDataset {
            key: DatasetKey::new("BTC-USDT", "4h"),
            display_symbol: "BingX:BTC-USDT".into(),
            records: vec![record(2), record(1)],
            gap_zones: vec![GapZoneRecord {
                time_ms: 1,
                open: 1.0,
                high: 2.0,
                low: 1.0,
                close: 2.0,
                volume: 1.0,
                body_bottom: 1.0,
                body_top: 2.0,
                body_ratio: Some(1.0),
                direction: GapDirection::Bullish,
            }],
            forecast: None,
        };
        assert!(matches!(
            validate_interactive_dataset(&non_inc),
            Err(ChartContractError::NonIncreasingTimestamp { index: 1, .. })
        ));
    }

    #[test]
    fn validates_forecast_ordering_and_finiteness() {
        let valid = InteractiveDataset {
            key: DatasetKey::new("BTC-USDT", "4h"),
            display_symbol: "BingX:BTC-USDT".into(),
            records: vec![record(1_000)],
            gap_zones: vec![],
            forecast: Some(vec![ForecastRecord {
                time: 2_000,
                original: 0.5,
                transformed: -0.5,
                mutual_high: 1.5,
                mutual_low: -1.5,
                mutual_mean: 0.0,
                orig_label: Some("䷗ #24 復 Fu (Return)".into()),
                trans_label: None,
                mutual_label: None,
                moving_line: Some(1),
                ti_yong: None,
            }]),
        };
        assert!(validate_interactive_dataset(&valid).is_ok());

        let overlaps_candle = InteractiveDataset {
            forecast: Some(vec![ForecastRecord {
                time: 1_000,
                original: 0.5,
                transformed: -0.5,
                mutual_high: 1.5,
                mutual_low: -1.5,
                mutual_mean: 0.0,
                orig_label: None,
                trans_label: None,
                mutual_label: None,
                moving_line: None,
                ti_yong: None,
            }]),
            ..valid.clone()
        };
        assert!(matches!(
            validate_interactive_dataset(&overlaps_candle),
            Err(ChartContractError::ForecastPrecedesCandles { .. })
        ));

        let non_finite = InteractiveDataset {
            forecast: Some(vec![ForecastRecord {
                time: 2_000,
                original: f64::NAN,
                transformed: 0.0,
                mutual_high: 0.0,
                mutual_low: 0.0,
                mutual_mean: 0.0,
                orig_label: None,
                trans_label: None,
                mutual_label: None,
                moving_line: None,
                ti_yong: None,
            }]),
            ..valid
        };
        assert!(matches!(
            validate_interactive_dataset(&non_finite),
            Err(ChartContractError::InvalidForecastValue { index: 0 })
        ));
    }
}
