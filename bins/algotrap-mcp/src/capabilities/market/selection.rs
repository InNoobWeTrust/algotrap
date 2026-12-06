//! Display windows over validated candle snapshots shared by bars and indicators.

mod grid;
mod time;

use super::candles::CandleBatch;
use algotrap_core::model::Timeframe;
use grid::{Coverage, Grid};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use std::ops::Range;
use time::{Span, moment, parse_parent_open, render};

pub use time::utc_stamp;

pub const MAX_LAST_ROWS: usize = 50;
pub const MAX_SKIP_ROWS: usize = 500;

/// A named variant requires a JSON object, not a positional Serde struct sequence.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub enum ParentRef {
    Candle {
        timeframe: Timeframe,
        /// Copy the parent candle's open as RFC3339 UTC (Z), without finer than millisecond precision.
        open_utc: String,
    },
}

impl ParentRef {
    /// Omission selects the tail; a present but invalid parent must never do so.
    pub fn when_present<'de, D: Deserializer<'de>>(input: D) -> Result<Option<Self>, D::Error> {
        Self::deserialize(input).map(Some)
    }
}

#[derive(Debug)]
pub struct ReadWindow {
    last_rows: usize,
    skip_rows: usize,
    include_forming: bool,
    parent: Option<Parent>,
}

impl ReadWindow {
    pub fn new(
        last_rows: usize,
        skip_rows: usize,
        include_forming: bool,
        parent: Option<ParentRef>,
    ) -> Result<Self, String> {
        if !(1..=MAX_LAST_ROWS).contains(&last_rows) {
            return Err(format!("last_rows must be between 1 and {MAX_LAST_ROWS}"));
        }
        if skip_rows > MAX_SKIP_ROWS {
            return Err(format!("skip_rows must be between 0 and {MAX_SKIP_ROWS}"));
        }
        Ok(Self {
            last_rows,
            skip_rows,
            include_forming,
            parent: parent.map(Parent::parse).transpose()?,
        })
    }

    /// Validate every resolved child interval before fetching its candles.
    pub fn validate_timeframe(&self, tf: Timeframe) -> Result<(), String> {
        match self.parent {
            Some(p) if tf.weight() >= p.timeframe.weight() => {
                Err("child timeframe must be shorter than parent timeframe".into())
            }
            _ => Ok(()),
        }
    }

    fn positions(&self, available: usize) -> Range<usize> {
        let end = available.saturating_sub(self.skip_rows);
        end.saturating_sub(self.last_rows)..end
    }
}

#[derive(Debug)]
pub struct SelectedWindow {
    pub meta: SeriesMeta,
    pub rows: Vec<SelectedRow>,
}

#[derive(Debug)]
pub struct SelectedRow {
    pub source_index: usize,
    pub stamp: RowStamp,
}

#[derive(Debug, Serialize)]
pub struct SeriesMeta {
    symbol: String,
    pub timeframe: Timeframe,
    parent: Option<Parent>,
    fetched_at_ms: i64,
    counts: Counts,
    #[serde(skip_serializing_if = "Option::is_none")]
    coverage: Option<Coverage>,
}

#[derive(Debug, Serialize)]
pub struct RowStamp {
    pub open_utc: String,
    pub close_utc: String,
    pub state: RowState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RowState {
    Closed,
    Forming,
}

/// Selects against the cache's oldest-first snapshot, never the caller's wall clock.
pub fn select_window(
    symbol: &str,
    tf: Timeframe,
    limit: u32,
    batch: &CandleBatch,
    w: &ReadWindow,
) -> Result<SelectedWindow, String> {
    w.validate_timeframe(tf)?;
    let data_error = |reason| format!("BingX series data integrity (timeframe={tf}): {reason}");
    let observations = eligible_observations(tf, batch, w.include_forming).map_err(data_error)?;
    let (rows, available, coverage) = if let Some(parent) = w.parent {
        let grid = Grid::new(parent.span, tf, batch, w.include_forming).map_err(data_error)?;
        let (rows, available, coverage) =
            select_parent(grid, &observations, w).map_err(data_error)?;
        (rows, available, Some(coverage))
    } else {
        let available = observations.len();
        let rows = observations[w.positions(available)]
            .iter()
            .map(Observation::row)
            .collect();
        (rows, available, None)
    };
    let meta = SeriesMeta {
        symbol: symbol.to_owned(),
        timeframe: tf,
        parent: w.parent,
        fetched_at_ms: batch.fetched_at_ms,
        counts: Counts {
            limit,
            fetched: batch.bars.len(),
            requested: w.last_rows,
            available,
            shown: rows.len(),
        },
        coverage,
    };
    Ok(SelectedWindow { meta, rows })
}

#[derive(Debug, Clone, Copy, Serialize)]
struct Parent {
    timeframe: Timeframe,
    #[serde(flatten)]
    span: Span,
}

impl Parent {
    fn parse(
        ParentRef::Candle {
            timeframe,
            open_utc,
        }: ParentRef,
    ) -> Result<Self, String> {
        let open = parse_parent_open(&open_utc)?;
        let span = Span::candle(timeframe, open).map_err(|reason| format!("parent {reason}"))?;
        Ok(Self { timeframe, span })
    }
}

#[derive(Debug, Serialize)]
struct Counts {
    limit: u32,
    fetched: usize,
    requested: usize,
    available: usize,
    shown: usize,
}

struct Observation {
    source_index: usize,
    span: Span,
    state: RowState,
}

impl Observation {
    fn row(&self) -> SelectedRow {
        SelectedRow {
            source_index: self.source_index,
            stamp: RowStamp {
                open_utc: render(self.span.open),
                close_utc: render(self.span.close),
                state: self.state,
            },
        }
    }
}

fn eligible_observations(
    tf: Timeframe,
    batch: &CandleBatch,
    include_forming: bool,
) -> Result<Vec<Observation>, &'static str> {
    let fetched = moment(batch.fetched_at_ms)
        .map_err(|_| "snapshot fetch time is outside the RFC3339 UTC range")?;
    let mut observations = Vec::new();
    for (source_index, candle) in batch.bars.iter().enumerate() {
        let span = Span::candle(tf, candle.time)?;
        if span.open > fetched {
            return Err("future candle open is after the snapshot fetch time");
        }
        let state = if span.close <= fetched {
            RowState::Closed
        } else {
            RowState::Forming
        };
        if state == RowState::Closed || include_forming {
            observations.push(Observation {
                source_index,
                span,
                state,
            });
        }
    }
    Ok(observations)
}

fn select_parent(
    grid: Grid,
    observations: &[Observation],
    w: &ReadWindow,
) -> Result<(Vec<SelectedRow>, usize, Coverage), &'static str> {
    let positions = w.positions(grid.eligible);
    let mut occupied = vec![false; positions.len()];
    let mut rows = Vec::new();
    let mut available = 0;
    let mut previous = None;
    // The batch is oldest first. Match exact opens *after* choosing eligible slots.
    for observation in observations {
        let Some(slot) = grid.eligible_slot(observation.span.open.timestamp_millis()) else {
            continue;
        };
        if previous == Some(slot) {
            return Err("duplicate opens make a parent slot ambiguous");
        }
        previous = Some(slot);
        available += 1;
        if positions.contains(&slot) {
            occupied[slot - positions.start] = true;
            rows.push(observation.row());
        }
    }
    let missing = positions
        .zip(occupied)
        .filter_map(|(slot, present)| (!present).then_some(slot));
    Ok((rows, available, grid.coverage(missing)?))
}

#[cfg(test)]
mod tests;
