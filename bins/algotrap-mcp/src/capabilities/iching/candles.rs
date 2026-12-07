//! Project Plum Blossom trajectories over selected candle times, without reading prices.

use crate::capabilities::market::{
    candles::CandleBatch,
    selection::{SelectedRow, SelectedWindow, utc_stamp},
};
use algotrap_core::ta::iching::{enrich_signal, iching_bar_trajectory};
use serde_json::{Value, json};

pub(super) fn project_with_forecast(
    batch: &CandleBatch,
    selected: &SelectedWindow,
    forecast_bars: Option<usize>,
) -> Result<Value, String> {
    let step_ms = selected.meta.timeframe.duration_ms();
    let rows = selected
        .rows
        .iter()
        .map(|row| project_row(batch, row, step_ms))
        .collect::<Result<Vec<_>, _>>()?;
    let mut payload = json!({"rows": rows});
    if let Some(count) = forecast_bars
        && count > 0
        && let Some(anchor_bar) = selected
            .rows
            .last()
            .and_then(|r| batch.bars.get(r.source_index))
            .or_else(|| batch.bars.last())
    {
        let (forecast, transitions) = super::forecast::build_forecast_payload(
            anchor_bar.time,
            selected.meta.timeframe,
            count,
        )?;
        payload["forecast"] = Value::Array(forecast);
        payload["transitions"] = Value::Array(transitions);
    }
    Ok(payload)
}

fn project_row(batch: &CandleBatch, row: &SelectedRow, step_ms: i64) -> Result<Value, String> {
    let bar = batch
        .bars
        .get(row.source_index)
        .ok_or("I-Ching row index does not reference its candle snapshot")?;
    let end = bar.time.saturating_add(step_ms);
    let cast = iching_bar_trajectory(bar.time, end).map_err(|error| format!("{error:?}"))?;
    let reading = enrich_signal(cast.terminal_cast).map_err(|error| format!("{error:?}"))?;

    let mut output = serde_json::to_value(&row.stamp).map_err(|error| error.to_string())?;
    output["trajectory_end_utc"] = json!(utc_stamp(end)?);
    output["terminal_cast_utc"] = json!(utc_stamp(cast.terminal_cast_time_ms)?);
    output["opening_cast"] = json!(cast.opening_cast);
    output["terminal_cast"] = json!(cast.terminal_cast);
    output["reading"] = json!(reading);
    output["iching_original_energy"] = json!(cast.energy_open);
    output["iching_transformed_energy"] = json!(cast.transformed_open);
    output["iching_mutual_energy"] = json!(cast.mutual_open);
    output["iching_open"] = json!(cast.energy_open);
    output["iching_high"] = json!(cast.energy_high);
    output["iching_low"] = json!(cast.energy_low);
    output["iching_close"] = json!(cast.energy_close);
    output["iching_moving_line_open"] = json!(cast.moving_line_open.map(f64::from));
    output["iching_moving_line"] = json!(cast.moving_line.map(f64::from));
    output["iching_transformed_close"] = json!(cast.transformed_close);
    output["iching_mutual_close"] = json!(cast.mutual_close);
    output["iching_mutual_high"] = json!(cast.mutual_high);
    output["iching_mutual_low"] = json!(cast.mutual_low);
    output["iching_mutual_mean"] = json!(cast.mutual_mean);
    Ok(output)
}
