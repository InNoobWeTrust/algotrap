//! Per-bar I-Ching trajectories using explicit timeframe duration (fixing tail collapse).

use crate::CoreResult;
use crate::model::{Kline, Timeframe};
use crate::ta::iching::{
    IchingForecastBar, IchingSignal, iching_bar_trajectory, materialize_iching_forecast,
};
use crate::time_utils::{default_iching_horizon_bars, iching_forecast_horizon};

/// One bar's Plum Blossom trajectory values.
#[derive(Debug, Clone, PartialEq)]
pub struct IchingBarRow {
    pub trajectory_end_ms: i64,
    pub terminal_cast_time_ms: i64,
    pub opening_cast: IchingSignal,
    pub terminal_cast: IchingSignal,
    pub energy_open: f64,
    pub energy_high: f64,
    pub energy_low: f64,
    pub energy_close: f64,
    pub moving_line: Option<u8>,
    pub transformed_open: f64,
    pub transformed_close: f64,
    pub mutual_open: f64,
    pub mutual_close: f64,
    pub mutual_high: f64,
    pub mutual_low: f64,
    pub mutual_mean: f64,
}

/// Computes I-Ching bar trajectories using `[kline.time, kline.time + timeframe.duration_ms())`.
///
/// Using `timeframe.duration_ms()` avoids collapsing the final candle to zero width and avoids
/// stretching an interval across exchange outages when candles are missing.
pub fn compute_iching_trajectory(
    klines: &[Kline],
    timeframe: Timeframe,
) -> CoreResult<Vec<IchingBarRow>> {
    let step_ms = timeframe.duration_ms();
    klines
        .iter()
        .map(|kline| {
            let end_ms = kline.time.saturating_add(step_ms);
            let traj = iching_bar_trajectory(kline.time, end_ms)?;
            Ok(IchingBarRow {
                trajectory_end_ms: end_ms,
                terminal_cast_time_ms: traj.terminal_cast_time_ms,
                opening_cast: traj.opening_cast,
                terminal_cast: traj.terminal_cast,
                energy_open: traj.energy_open,
                energy_high: traj.energy_high,
                energy_low: traj.energy_low,
                energy_close: traj.energy_close,
                moving_line: traj.moving_line,
                transformed_open: traj.transformed_open,
                transformed_close: traj.transformed_close,
                mutual_open: traj.mutual_open,
                mutual_close: traj.mutual_close,
                mutual_high: traj.mutual_high,
                mutual_low: traj.mutual_low,
                mutual_mean: traj.mutual_mean,
            })
        })
        .collect()
}

/// Computes forward calendar I-Ching horizon bars strictly after `last_open_ms`.
pub fn compute_iching_forecast(
    last_open_ms: i64,
    timeframe: Timeframe,
    bars: Option<usize>,
) -> CoreResult<Vec<IchingForecastBar>> {
    let count = bars.unwrap_or_else(|| default_iching_horizon_bars(timeframe));
    let intervals = iching_forecast_horizon(last_open_ms, timeframe, count);
    materialize_iching_forecast(&intervals)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_bar_keeps_nonzero_timeframe_duration() {
        let klines = vec![Kline {
            open: 100.0,
            high: 101.0,
            low: 99.0,
            close: 100.5,
            volume: 10.0,
            time: 1_704_067_200_000, // 2024-01-01T00:00Z
            adjclose: None,
        }];
        let rows = compute_iching_trajectory(&klines, Timeframe::H4).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].trajectory_end_ms, 1_704_067_200_000 + 4 * 3_600_000);
        // 4h window crosses CST+08 09:00 boundary, so terminal cast advances past open.
        assert!(rows[0].terminal_cast_time_ms > klines[0].time);
    }
}
