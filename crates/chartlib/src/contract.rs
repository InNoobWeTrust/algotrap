use algotrap_core::indicators::GapZoneRecord;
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

/// One ticker/timeframe payload supplied to the canonical template.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InteractiveDataset {
    pub key: DatasetKey,
    pub display_symbol: String,
    pub records: Vec<ChartRecord>,
    pub gap_zones: Vec<GapZoneRecord>,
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
        };
        assert!(matches!(
            validate_interactive_dataset(&non_inc),
            Err(ChartContractError::NonIncreasingTimestamp { index: 1, .. })
        ));
    }
}
