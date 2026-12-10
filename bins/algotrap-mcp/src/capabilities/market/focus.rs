//! Common multi-interval candle selection for named readings; no calculation or risk settings.

use super::profiles::{MAX_TIMEFRAMES, TickerProfiles, validate_timeframes};
use super::selection::{MAX_LAST_ROWS, MAX_SKIP_ROWS, ParentRef, ReadWindow};
use algotrap_core::{exchange::bingx::MAX_LIMIT, model::Timeframe};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CandleFocus {
    /// Required BingX ticker symbol, such as BTC-USDT.
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    symbol: String,
    /// Choose intervals in caller order. Omitted requests only the first configured interval, or 4h.
    #[schemars(length(min = 1, max = MAX_TIMEFRAMES), extend("uniqueItems" = true))]
    timeframes: Option<Vec<Timeframe>>,
    /// Number of candles requested from BingX per interval, before row selection.
    #[serde(default = "default_limit")]
    #[schemars(range(min = 1, max = MAX_LIMIT))]
    limit: u32,
    /// Return up to this many rows per interval, ending before the skipped rows.
    #[serde(default = "default_last_rows")]
    #[schemars(range(min = 1, max = MAX_LAST_ROWS))]
    last_rows: usize,
    /// Omit this many newest eligible rows; selection remains anchored to the snapshot.
    #[serde(default)]
    #[schemars(range(min = 0, max = MAX_SKIP_ROWS))]
    skip_rows: usize,
    /// Include a still-forming candle when it is within the snapshot time.
    #[serde(default)]
    include_forming: bool,
    /// Optional parent interval/open reference for selecting fully contained child slots.
    #[serde(
        default,
        deserialize_with = "ParentRef::when_present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "ParentRef")]
    parent: Option<ParentRef>,
}

pub struct ResolvedFocus {
    pub symbol: String,
    pub timeframes: Vec<Timeframe>,
    pub configured_timeframes: Option<Vec<Timeframe>>,
    pub limit: u32,
    pub read_window: ReadWindow,
}

impl CandleFocus {
    /// Constructs a `CandleFocus` from validated/parsed parts (for tool wrappers extending candle mode).
    pub fn from_parts(
        symbol: String,
        timeframes: Option<Vec<Timeframe>>,
        limit: u32,
        last_rows: usize,
        skip_rows: usize,
        include_forming: bool,
        parent: Option<ParentRef>,
    ) -> Self {
        Self {
            symbol,
            timeframes,
            limit,
            last_rows,
            skip_rows,
            include_forming,
            parent,
        }
    }

    pub fn resolve(self, profiles: &TickerProfiles) -> Result<ResolvedFocus, String> {
        // Keep the provider symbol byte-for-byte, as for the raw candle tool.
        if self.symbol.trim().is_empty() {
            return Err("symbol must be nonblank".into());
        }
        if !(1..=MAX_LIMIT).contains(&self.limit) {
            return Err(format!("limit must be between 1 and {MAX_LIMIT}"));
        }
        let profile = profiles.find(&self.symbol);
        let (timeframes, configured_timeframes) = match self.timeframes {
            Some(timeframes) => (timeframes, None),
            None => {
                let configured = profile.map(|(intervals, _)| intervals.to_vec());
                let first = configured
                    .as_ref()
                    .and_then(|intervals| intervals.first())
                    .copied()
                    .unwrap_or(Timeframe::H4);
                (vec![first], configured)
            }
        };
        validate_timeframes(&timeframes)?;
        let read_window = ReadWindow::new(
            self.last_rows,
            self.skip_rows,
            self.include_forming,
            self.parent,
        )?;
        for &timeframe in &timeframes {
            read_window.validate_timeframe(timeframe)?;
        }

        Ok(ResolvedFocus {
            symbol: self.symbol,
            timeframes,
            configured_timeframes,
            limit: self.limit,
            read_window,
        })
    }
}

fn default_limit() -> u32 {
    MAX_LIMIT
}

fn default_last_rows() -> usize {
    1
}
