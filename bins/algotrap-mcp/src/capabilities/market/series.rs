//! Fetch, select and timestamp candle-backed readings. The caller supplies one calculation.

pub use super::focus::{CandleFocus, ResolvedFocus};
use super::{
    candles::{CandleBatch, CandleRequests},
    pages::model_page,
    selection::{SelectedWindow, select_window, utc_stamp},
};
use algotrap_core::model::Timeframe;
use futures::future::join_all;
use rmcp::{
    ErrorData, RoleServer,
    model::{CallToolResult, ContentBlock},
    service::RequestContext,
};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::Semaphore,
    task::spawn_blocking,
    time::{Instant, timeout_at},
};

// Leave time to deliver partial results within the Agent's 60-second deadline.
const INTERVAL_BUDGET: Duration = Duration::from_secs(45);
// A cancelled request does not stop native code. Keep the permit inside each blocking job.
static CALCULATIONS: Semaphore = Semaphore::const_new(2);

/// Each projection receives the original, unsliced candle batch and selected source indices.
/// `extra` carries calculation-specific provenance (such as effective periods or cast policy).
pub async fn read_series<P>(
    candles: &CandleRequests,
    focus: ResolvedFocus,
    mut extra: Value,
    ctx: RequestContext<RoleServer>,
    project: P,
) -> Result<CallToolResult, ErrorData>
where
    P: Fn(&CandleBatch, &SelectedWindow) -> Result<Value, String> + Send + Sync + 'static,
{
    let focus = Arc::new(focus);
    let project = Arc::new(project);
    let deadline = Instant::now() + INTERVAL_BUDGET;
    let reads = focus.timeframes.iter().map(|&tf| {
        let read = one_interval(candles, Arc::clone(&focus), tf, Arc::clone(&project));
        async move {
            match timeout_at(deadline, read).await {
                Ok(Ok(series)) => series,
                Ok(Err(error)) => json!({"timeframe": tf, "error": error}),
                Err(_) => json!({"timeframe": tf, "error": "Candle series timed out"}),
            }
        }
    });
    let cancelled = || ErrorData::internal_error("request cancelled", None);
    let frames = ctx
        .ct
        .run_until_cancelled(join_all(reads))
        .await
        .ok_or_else(cancelled)?;
    if ctx.ct.is_cancelled() {
        return Err(cancelled());
    }
    let succeeded = frames.iter().any(|frame| frame.get("error").is_none());
    extra["symbol"] = json!(focus.symbol);
    extra["requested_bars_per_interval"] = json!(focus.limit);
    if let Some(configured) = &focus.configured_timeframes {
        extra["configured_timeframes"] = json!(configured);
    }
    extra["frames"] = Value::Array(frames);
    Ok(match model_page(extra) {
        Ok(text) if succeeded => CallToolResult::success(vec![ContentBlock::text(text)]),
        Ok(text) => CallToolResult::error(vec![ContentBlock::text(text)]),
        Err(reason) => CallToolResult::error(vec![ContentBlock::text(reason)]),
    })
}

async fn one_interval<P>(
    candles: &CandleRequests,
    focus: Arc<ResolvedFocus>,
    tf: Timeframe,
    project: Arc<P>,
) -> Result<Value, String>
where
    P: Fn(&CandleBatch, &SelectedWindow) -> Result<Value, String> + Send + Sync + 'static,
{
    let batch = candles.get(&focus.symbol, tf, focus.limit).await?;
    let permit = CALCULATIONS
        .acquire()
        .await
        .map_err(|_| "Calculation unavailable")?;
    spawn_blocking(move || {
        let _permit = permit;
        let window = select_window(&focus.symbol, tf, focus.limit, &batch, &focus.read_window)?;
        // Reject duplicate open timestamps so every child slot has a unique key.
        if batch
            .bars
            .windows(2)
            .any(|pair| pair[0].time == pair[1].time)
        {
            return Err("Duplicate candle opens make reading identity ambiguous".into());
        }
        let mut frame = project(&batch, &window)?;
        let meta = serde_json::to_value(&window.meta).map_err(|_| "Invalid series metadata")?;
        if let (Some(result), Value::Object(fields)) = (frame.as_object_mut(), meta) {
            result.extend(fields);
        } else {
            return Err("Invalid candle series projection".into());
        }
        frame["history"] = json!({
            "frame_input_bars": batch.bars.len(),
            "bars_through_last_row": window.rows.last().map_or(0, |row| row.source_index + 1),
            "first_open_utc": batch.bars.first().map(|bar| utc_stamp(bar.time)).transpose()?,
        });
        Ok(frame)
    })
    .await
    .map_err(|_| "Candle calculation did not finish")?
}
