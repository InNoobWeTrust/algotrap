//! I-Ching cast trajectories materialized over market-bar time ranges `[open, close)`.

use super::{IchingSignal, LeapMonthPolicy, calendar, plum_blossom_signal_with_policy};
use crate::{CoreError, CoreResult};
use chrono::Timelike;

const HOUR_MS: i64 = 60 * 60 * 1_000;

/// I-Ching per-channel trajectory data for one market bar.
#[derive(Debug, Clone, PartialEq)]
pub struct IchingBarTrajectory {
    pub energy_open: f64,
    pub energy_high: f64,
    pub energy_low: f64,
    pub energy_close: f64,
    pub transformed_open: f64,
    pub transformed_close: f64,
    pub mutual_open: f64,
    pub mutual_close: f64,
    pub mutual_high: f64,
    pub mutual_low: f64,
    pub mutual_mean: f64,
    pub moving_line_open: Option<u8>,
    pub moving_line: Option<u8>,
    pub opening_cast: IchingSignal,
    pub terminal_cast: IchingSignal,
    pub terminal_cast_time_ms: i64,
}

/// Computes the Plum Blossom cast trajectory contained within `[bar_open_time_ms, bar_close_time_ms)`.
pub fn iching_bar_trajectory(
    bar_open_time_ms: i64,
    bar_close_time_ms: i64,
) -> CoreResult<IchingBarTrajectory> {
    let duration_ms = bar_close_time_ms
        .checked_sub(bar_open_time_ms)
        .ok_or_else(|| CoreError::Validation("I-Ching bar duration overflows i64".into()))?;
    if duration_ms < 0 {
        return Err(CoreError::Validation(
            "I-Ching bar close time must not precede its open time".into(),
        ));
    }

    let mut trajectory = trajectory_at(bar_open_time_ms)?;
    if duration_ms == 0 {
        return Ok(trajectory);
    }

    let mut mutual_high = trajectory.mutual_close;
    let mut mutual_low = trajectory.mutual_close;
    let mut mutual_sum = trajectory.mutual_close;
    let mut cast_count: u32 = 1;

    let mut boundary = bar_open_time_ms
        .div_euclid(HOUR_MS)
        .checked_add(1)
        .and_then(|hour| hour.checked_mul(HOUR_MS))
        .ok_or_else(|| CoreError::Validation("I-Ching cast boundary overflows i64".into()))?;

    while boundary < bar_close_time_ms {
        let datetime = chrono::DateTime::from_timestamp_millis(boundary).ok_or_else(|| {
            CoreError::Computation(format!("I-Ching cast time {boundary} is out of range"))
        })?;
        let (_, local_time) = calendar::to_local_datetime(datetime);
        let local_hour = local_time.hour();

        if local_hour == 0 || local_hour % 2 == 1 {
            let next = trajectory_at(boundary)?;
            trajectory.energy_high = trajectory.energy_high.max(next.energy_close);
            trajectory.energy_low = trajectory.energy_low.min(next.energy_close);
            trajectory.energy_close = next.energy_close;
            trajectory.transformed_close = next.transformed_close;
            trajectory.mutual_close = next.mutual_close;
            trajectory.moving_line = next.moving_line;
            trajectory.terminal_cast = next.terminal_cast;
            trajectory.terminal_cast_time_ms = next.terminal_cast_time_ms;
            mutual_high = mutual_high.max(next.mutual_close);
            mutual_low = mutual_low.min(next.mutual_close);
            mutual_sum += next.mutual_close;
            cast_count = cast_count
                .checked_add(1)
                .ok_or_else(|| CoreError::Validation("I-Ching cast count overflows".into()))?;
        }
        boundary = boundary
            .checked_add(HOUR_MS)
            .ok_or_else(|| CoreError::Validation("I-Ching cast boundary overflows i64".into()))?;
    }

    trajectory.mutual_high = mutual_high;
    trajectory.mutual_low = mutual_low;
    trajectory.mutual_mean = mutual_sum / f64::from(cast_count);
    Ok(trajectory)
}

fn trajectory_at(time_ms: i64) -> CoreResult<IchingBarTrajectory> {
    let datetime = chrono::DateTime::from_timestamp_millis(time_ms).ok_or_else(|| {
        CoreError::Computation(format!("I-Ching cast time {time_ms} is out of range"))
    })?;
    let signal = plum_blossom_signal_with_policy(datetime, LeapMonthPolicy::Allow)?;
    let energy = signal.original.energy();
    let transformed_close = signal
        .transformed
        .ok_or_else(|| CoreError::Computation("Plum Blossom transformed channel missing".into()))?
        .energy();
    let mutual_energy = signal.mutual.energy();
    Ok(IchingBarTrajectory {
        energy_open: energy,
        energy_high: energy,
        energy_low: energy,
        energy_close: energy,
        transformed_open: transformed_close,
        transformed_close,
        mutual_open: mutual_energy,
        mutual_close: mutual_energy,
        mutual_high: mutual_energy,
        mutual_low: mutual_energy,
        mutual_mean: mutual_energy,
        moving_line_open: signal.moving_line,
        moving_line: signal.moving_line,
        opening_cast: signal,
        terminal_cast: signal,
        terminal_cast_time_ms: time_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    #[test]
    fn crosses_cst_branch_boundary_and_computes_mutual_band() {
        let open_ms = Utc
            .with_ymd_and_hms(2024, 1, 1, 16, 30, 0)
            .unwrap()
            .timestamp_millis();
        let boundary_ms = Utc
            .with_ymd_and_hms(2024, 1, 1, 17, 0, 0)
            .unwrap()
            .timestamp_millis();
        let close_ms = Utc
            .with_ymd_and_hms(2024, 1, 1, 18, 0, 0)
            .unwrap()
            .timestamp_millis();

        let open_sig = plum_blossom_signal_with_policy(
            chrono::DateTime::from_timestamp_millis(open_ms).unwrap(),
            LeapMonthPolicy::Allow,
        )
        .unwrap();
        let bound_sig = plum_blossom_signal_with_policy(
            chrono::DateTime::from_timestamp_millis(boundary_ms).unwrap(),
            LeapMonthPolicy::Allow,
        )
        .unwrap();
        let traj = iching_bar_trajectory(open_ms, close_ms).unwrap();
        assert_eq!(traj.terminal_cast_time_ms, boundary_ms);
        assert_eq!(traj.energy_close, bound_sig.original.energy());
        let expected_mean = (open_sig.mutual.energy() + bound_sig.mutual.energy()) / 2.0;
        assert!((traj.mutual_mean - expected_mean).abs() < 1e-9);
    }
}
