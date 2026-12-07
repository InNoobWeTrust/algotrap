//! Pure calendar Plum Blossom horizon forecast and shared forecast payload builder.

use crate::capabilities::market::selection::utc_stamp;
use algotrap_core::CoreError;
use algotrap_core::indicators::compute_iching_forecast;
use algotrap_core::model::Timeframe;
use algotrap_core::ta::iching::{
    IchingForecastBar, LeapMonthPolicy, TIME_POLICY_ID, enrich_signal, hexagram_meta,
    iching_bar_trajectory,
};
use algotrap_core::time_utils::{
    align_bar_open_ms, bar_scheduled_close_ms, default_iching_horizon_bars,
};
use chrono::Utc;
use rmcp::{
    ErrorData, RoleServer,
    model::{CallToolResult, ContentBlock},
    service::RequestContext,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

pub(super) const MAX_HORIZON_BARS: usize = 60;

/// Pure calendar forecast input (no BingX symbol required).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct PlumBlossomForecastArguments {
    /// Target timeframe for future calendar bar alignment and stepping.
    pub timeframe: Timeframe,
    /// Number of future bars to project (`1..=60`). Defaults to 10 (`1m`–`3d`), 5 (`1w`), or 2 (`1M`).
    #[schemars(range(min = 1, max = 60))]
    pub horizon_bars: Option<usize>,
    /// Optional RFC3339 anchor instant with offset; defaults to current UTC time.
    pub from_datetime: Option<String>,
    /// Optional leap-month policy for reporting provenance; bar trajectories use Allow.
    pub leap_month_policy: Option<LeapMonthPolicy>,
}

/// Shared payload (`forecast` bars + `transitions`) for both pure calendar and candle-backed modes.
pub(super) fn build_forecast_payload(
    anchor_open_ms: i64,
    timeframe: Timeframe,
    horizon_bars: usize,
) -> Result<(Vec<Value>, Vec<Value>), String> {
    if !(1..=MAX_HORIZON_BARS).contains(&horizon_bars) {
        return Err(format!(
            "horizon_bars / forecast_bars must be between 1 and {MAX_HORIZON_BARS}"
        ));
    }
    let bars = compute_iching_forecast(anchor_open_ms, timeframe, Some(horizon_bars))
        .map_err(|e| format!("{e:?}"))?;
    let anchor_close_ms = bar_scheduled_close_ms(anchor_open_ms, timeframe)
        .ok_or_else(|| "Anchor bar close overflows timestamp range".to_owned())?;
    let anchor_traj =
        iching_bar_trajectory(anchor_open_ms, anchor_close_ms).map_err(|e| format!("{e:?}"))?;
    let anchor_q = anchor_traj.terminal_cast.original.hexagram();

    serialize_forecast_and_transitions(anchor_q, &bars)
}

fn serialize_forecast_and_transitions(
    initial_q: u8,
    bars: &[IchingForecastBar],
) -> Result<(Vec<Value>, Vec<Value>), String> {
    let mut forecast = Vec::with_capacity(bars.len());
    let mut transitions = Vec::new();
    let mut prev_q = initial_q;

    for (idx, bar) in bars.iter().enumerate() {
        let offset = idx + 1;
        let traj = &bar.trajectory;
        let reading = enrich_signal(traj.terminal_cast).map_err(|e| format!("{e:?}"))?;
        let open_utc = utc_stamp(bar.bar_open_ms)?;
        let close_utc = utc_stamp(bar.bar_close_ms)?;
        let terminal_cast_utc = utc_stamp(traj.terminal_cast_time_ms)?;

        let cur_q = traj.terminal_cast.original.hexagram();
        if cur_q != prev_q {
            let from_meta = hexagram_meta(prev_q).map_err(|e| format!("{e:?}"))?;
            let to_meta = hexagram_meta(cur_q).map_err(|e| format!("{e:?}"))?;
            let energy_before = f64::from(prev_q) - 31.5;
            let energy_after = traj.terminal_cast.original.energy();
            transitions.push(json!({
                "offset": offset,
                "open_utc": open_utc,
                "from_hexagram": from_meta.short_label(),
                "to_hexagram": to_meta.short_label(),
                "energy_before": energy_before,
                "energy_after": energy_after,
                "energy_delta": energy_after - energy_before,
                "ti_yong_arc": reading.ti_yong.as_ref().map(|ty| ty.phase_arc.clone()),
            }));
            prev_q = cur_q;
        }

        forecast.push(json!({
            "offset": offset,
            "open_utc": open_utc,
            "close_utc": close_utc,
            "terminal_cast_utc": terminal_cast_utc,
            "energy_open": traj.energy_open,
            "energy_high": traj.energy_high,
            "energy_low": traj.energy_low,
            "energy_close": traj.energy_close,
            "transformed_close": traj.transformed_close,
            "mutual_mean": traj.mutual_mean,
            "reading": reading,
        }));
    }

    Ok((forecast, transitions))
}

pub(super) async fn read_forecast(
    arguments: PlumBlossomForecastArguments,
    ctx: RequestContext<RoleServer>,
) -> Result<CallToolResult, ErrorData> {
    super::cancellation_boundary(&ctx).await?;
    let instant = match arguments.from_datetime.as_deref() {
        Some(raw) => match super::parse_datetime(raw) {
            Ok(dt) => dt,
            Err(err) => return Ok(super::tool_error(err)),
        },
        None => Utc::now(),
    };
    let policy = arguments
        .leap_month_policy
        .unwrap_or(LeapMonthPolicy::Allow);
    let horizon_bars = arguments
        .horizon_bars
        .unwrap_or_else(|| default_iching_horizon_bars(arguments.timeframe));

    if !(1..=MAX_HORIZON_BARS).contains(&horizon_bars) {
        return Ok(super::tool_error(CoreError::Validation(format!(
            "horizon_bars must be between 1 and {MAX_HORIZON_BARS}"
        ))));
    }

    let anchor_open_ms = align_bar_open_ms(instant, arguments.timeframe);
    let anchor_close_ms = match bar_scheduled_close_ms(anchor_open_ms, arguments.timeframe) {
        Some(close) => close,
        None => {
            return Ok(super::tool_error(CoreError::Validation(
                "forecast anchor bar close overflows timestamp range".into(),
            )));
        }
    };

    super::cancellation_boundary(&ctx).await?;
    let current_traj = match iching_bar_trajectory(anchor_open_ms, anchor_close_ms) {
        Ok(traj) => traj,
        Err(err) => return Ok(super::tool_error(err)),
    };
    let current_reading = match enrich_signal(current_traj.terminal_cast) {
        Ok(r) => r,
        Err(err) => return Ok(super::tool_error(err)),
    };
    let (forecast, transitions) =
        match build_forecast_payload(anchor_open_ms, arguments.timeframe, horizon_bars) {
            Ok(res) => res,
            Err(reason) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(reason)]));
            }
        };

    let current_open_utc = match utc_stamp(anchor_open_ms) {
        Ok(s) => s,
        Err(err) => return Ok(CallToolResult::error(vec![ContentBlock::text(err)])),
    };
    let current_close_utc = match utc_stamp(anchor_close_ms) {
        Ok(s) => s,
        Err(err) => return Ok(CallToolResult::error(vec![ContentBlock::text(err)])),
    };
    let current_terminal_utc = match utc_stamp(current_traj.terminal_cast_time_ms) {
        Ok(s) => s,
        Err(err) => return Ok(CallToolResult::error(vec![ContentBlock::text(err)])),
    };

    let payload = json!({
        "mode": "calendar_forecast",
        "timeframe": arguments.timeframe,
        "anchor_datetime": instant.to_rfc3339(),
        "time_policy": TIME_POLICY_ID,
        "leap_month_policy": policy,
        "horizon_bars": horizon_bars,
        "current": {
            "open_utc": current_open_utc,
            "close_utc": current_close_utc,
            "terminal_cast_utc": current_terminal_utc,
            "energy_open": current_traj.energy_open,
            "energy_high": current_traj.energy_high,
            "energy_low": current_traj.energy_low,
            "energy_close": current_traj.energy_close,
            "transformed_close": current_traj.transformed_close,
            "mutual_mean": current_traj.mutual_mean,
            "reading": current_reading,
        },
        "forecast": forecast,
        "transitions": transitions,
    });

    Ok(CallToolResult::success(vec![ContentBlock::text(
        payload.to_string(),
    )]))
}
