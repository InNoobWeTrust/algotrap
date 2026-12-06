//! Native bars boundary: validate a focused read and project selected cached candles.

use super::{
    candles::{CandleBatch, CandleRequests},
    selection::{
        MAX_LAST_ROWS, MAX_SKIP_ROWS, ParentRef, ReadWindow, RowStamp, SelectedWindow, SeriesMeta,
        select_window,
    },
};
use algotrap_core::{
    exchange::bingx::MAX_LIMIT,
    model::{Kline, Timeframe},
};
use rmcp::{
    ErrorData, RoleServer,
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock},
    service::RequestContext,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const MAX_TEXT_BYTES: usize = 20_480;
const NARROW: &str = "BingX bars result cannot fit in one tool response. Reduce last_rows.";

/// Read a focused series from the shared BingX futures candle snapshot.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BarsArguments {
    /// Nonblank; otherwise forwarded byte-for-byte, without exchange grammar repair.
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    symbol: String,
    /// Canonical candle interval; defaults to 4h.
    #[serde(default = "default_timeframe")]
    timeframe: Timeframe,
    /// Number of candles requested from BingX, independent of the display window.
    #[serde(default = "default_limit")]
    #[schemars(range(min = 1, max = MAX_LIMIT))]
    limit: u32,
    /// Select up to this many newest eligible rows (whole slots within a parent).
    #[serde(default = "default_last_rows")]
    #[schemars(range(min = 1, max = MAX_LAST_ROWS))]
    last_rows: usize,
    /// Skip this many newest eligible rows (whole slots within a parent).
    #[serde(default)]
    #[schemars(range(min = 0, max = MAX_SKIP_ROWS))]
    skip_rows: usize,
    /// Include an in-progress candle as of the snapshot; defaults to false.
    #[serde(default)]
    include_forming: bool,
    /// Optional containing window, identified by the actual parent row's UTC open.
    #[serde(
        default,
        deserialize_with = "ParentRef::when_present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "ParentRef")]
    parent: Option<ParentRef>,
}

/// Returns one complete selected series from the server's shared candle request source.
pub async fn bingx_futures_bars(
    candles: &CandleRequests,
    Parameters(arguments): Parameters<BarsArguments>,
    ctx: RequestContext<RoleServer>,
) -> Result<CallToolResult, ErrorData> {
    check_cancelled(&ctx)?;
    let query =
        validate_arguments(arguments).map_err(|reason| ErrorData::invalid_params(reason, None))?;
    check_cancelled(&ctx)?;
    // Await in the request task. Cancelling this wait does not cancel other callers
    // of the same key or guarantee that upstream has stopped processing the GET.
    let fetched = ctx
        .ct
        .run_until_cancelled(candles.get(&query.symbol, query.timeframe, query.limit))
        .await;
    check_cancelled(&ctx)?;
    let fetched = fetched.ok_or_else(|| ErrorData::internal_error("request cancelled", None))?;
    let result = match fetched {
        Ok(batch) => batch_result(&query, &batch),
        Err(error) => Ok(tool_error(error)),
    };
    // Native cancellation polling is completion-biased; recheck even after Ready.
    check_cancelled(&ctx)?;
    result
}

struct BarsQuery {
    symbol: String,
    timeframe: Timeframe,
    limit: u32,
    window: ReadWindow,
}

fn default_timeframe() -> Timeframe {
    Timeframe::H4
}

fn default_limit() -> u32 {
    MAX_LIMIT
}

fn default_last_rows() -> usize {
    1
}

fn check_cancelled(ctx: &RequestContext<RoleServer>) -> Result<(), ErrorData> {
    if ctx.ct.is_cancelled() {
        Err(ErrorData::internal_error("request cancelled", None))
    } else {
        Ok(())
    }
}

fn validate_arguments(arguments: BarsArguments) -> Result<BarsQuery, String> {
    if arguments.symbol.trim().is_empty() {
        return Err("symbol must be nonblank".into());
    }
    if !(1..=MAX_LIMIT).contains(&arguments.limit) {
        return Err(format!("limit must be between 1 and {MAX_LIMIT}"));
    }
    let window = ReadWindow::new(
        arguments.last_rows,
        arguments.skip_rows,
        arguments.include_forming,
        arguments.parent,
    )?;
    window.validate_timeframe(arguments.timeframe)?;
    Ok(BarsQuery {
        symbol: arguments.symbol,
        timeframe: arguments.timeframe,
        limit: arguments.limit,
        window,
    })
}

fn batch_result(query: &BarsQuery, batch: &CandleBatch) -> Result<CallToolResult, ErrorData> {
    match select_window(
        &query.symbol,
        query.timeframe,
        query.limit,
        batch,
        &query.window,
    ) {
        Ok(selected) => bars_result(batch, selected),
        Err(error) => Ok(tool_error(error)),
    }
}

fn bars_result(batch: &CandleBatch, selected: SelectedWindow) -> Result<CallToolResult, ErrorData> {
    let mut rows = Vec::with_capacity(selected.rows.len());
    for row in selected.rows {
        let bar = batch
            .bars
            .get(row.source_index)
            .ok_or_else(|| ErrorData::internal_error("BingX bars row index is invalid", None))?;
        rows.push(TimedBar {
            stamp: row.stamp,
            values: ohlcv(bar)?,
        });
    }
    let json = serde_json::to_string(&BarsOutput {
        meta: selected.meta,
        rows,
    })
    .map_err(|_| ErrorData::internal_error("BingX bars result serialization failed", None))?;
    if json.len() > MAX_TEXT_BYTES {
        return Ok(tool_error(NARROW.into()));
    }
    Ok(CallToolResult::success(vec![ContentBlock::text(json)]))
}

#[derive(Serialize)]
struct BarsOutput {
    #[serde(flatten)]
    meta: SeriesMeta,
    rows: Vec<TimedBar>,
}

#[derive(Serialize)]
struct TimedBar {
    #[serde(flatten)]
    stamp: RowStamp,
    #[serde(flatten)]
    values: Value,
}

// Reuse Kline's strict numeric encoding. The signed epoch is already in the row stamp.
fn ohlcv(bar: &Kline) -> Result<Value, ErrorData> {
    let invalid = || ErrorData::internal_error("BingX candle serialization failed", None);
    let mut fields = serde_json::to_value(bar).map_err(|_| invalid())?;
    fields.as_object_mut().ok_or_else(invalid)?.remove("time");
    Ok(fields)
}

fn tool_error(message: String) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message)])
}

#[cfg(test)]
#[path = "bingx_tests.rs"]
mod tests;
