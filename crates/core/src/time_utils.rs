//! UTC candle-close and schedule-alignment helpers.

use crate::model::Timeframe;
use chrono::{DateTime, Datelike, Months, TimeZone, Timelike, Utc, Weekday};
use core::time::Duration;

const SECONDS_PER_DAY: u64 = 86_400;

/// Checks if `now` is within `tolerance` of a multiple of `period` since Unix epoch.
pub fn is_time_multiple_of_period(
    period: Duration,
    now: DateTime<Utc>,
    tolerance: Option<Duration>,
) -> bool {
    let period_seconds = period.as_secs();
    if period_seconds == 0 || now.timestamp() < 0 {
        return false;
    }
    let ts = now.timestamp() as u64;
    let tolerance_seconds = tolerance.map_or(0, |t| t.as_secs());
    let remainder = ts % period_seconds;
    remainder <= tolerance_seconds || (period_seconds - remainder) <= tolerance_seconds
}

/// Checks if `now` is at the closing boundary of `tf` within optional `tolerance`.
pub fn is_closing_timeframe(
    tf: &Timeframe,
    now: DateTime<Utc>,
    tolerance: Option<Duration>,
) -> Result<bool, String> {
    let tolerance_seconds = tolerance.map_or(0, |t| t.as_secs());
    match tf {
        Timeframe::M1 => Ok(is_time_multiple_of_period(
            Duration::from_secs(60),
            now,
            tolerance,
        )),
        Timeframe::M5 => Ok(is_time_multiple_of_period(
            Duration::from_secs(300),
            now,
            tolerance,
        )),
        Timeframe::M15 => Ok(is_time_multiple_of_period(
            Duration::from_secs(900),
            now,
            tolerance,
        )),
        Timeframe::M30 => Ok(is_time_multiple_of_period(
            Duration::from_secs(1_800),
            now,
            tolerance,
        )),
        Timeframe::H1 => Ok(is_time_multiple_of_period(
            Duration::from_secs(3_600),
            now,
            tolerance,
        )),
        Timeframe::H2 => Ok(is_time_multiple_of_period(
            Duration::from_secs(7_200),
            now,
            tolerance,
        )),
        Timeframe::H4 => Ok(is_time_multiple_of_period(
            Duration::from_secs(14_400),
            now,
            tolerance,
        )),
        Timeframe::H6 => Ok(is_time_multiple_of_period(
            Duration::from_secs(21_600),
            now,
            tolerance,
        )),
        Timeframe::H8 => Ok(is_time_multiple_of_period(
            Duration::from_secs(28_800),
            now,
            tolerance,
        )),
        Timeframe::H12 => Ok(is_time_multiple_of_period(
            Duration::from_secs(43_200),
            now,
            tolerance,
        )),
        Timeframe::D1 => {
            let secs = u64::from(now.num_seconds_from_midnight());
            Ok(secs <= tolerance_seconds || (SECONDS_PER_DAY - secs) <= tolerance_seconds)
        }
        Timeframe::D3 => Ok(is_time_multiple_of_period(
            Duration::from_secs(259_200),
            now,
            tolerance,
        )),
        Timeframe::W1 => {
            if tolerance_seconds > SECONDS_PER_DAY {
                return Err(format!(
                    "Tolerance too big, must be less than a day: {tolerance:#?}"
                ));
            }
            let secs = u64::from(now.num_seconds_from_midnight());
            let is_monday_start = now.weekday() == Weekday::Mon && secs <= tolerance_seconds;
            let is_sunday_end =
                now.weekday() == Weekday::Sun && secs >= SECONDS_PER_DAY - tolerance_seconds;
            Ok(is_monday_start || is_sunday_end)
        }
        Timeframe::MOS1 => {
            if tolerance_seconds > SECONDS_PER_DAY {
                return Err(format!(
                    "Tolerance too big, must be less than a day: {tolerance:#?}"
                ));
            }
            let secs = u64::from(now.num_seconds_from_midnight());
            let is_first_day_start = now.day() == 1 && secs <= tolerance_seconds;
            let is_last_day_end = (now + Duration::from_secs(SECONDS_PER_DAY)).day() == 1
                && secs >= SECONDS_PER_DAY - tolerance_seconds;
            Ok(is_first_day_start || is_last_day_end)
        }
    }
}

/// Calculates seconds from `now` until the next candle close for `tf` (0 if on boundary).
pub fn seconds_until_next_close(tf: &Timeframe, now: DateTime<Utc>) -> u64 {
    let ts = now.timestamp().max(0) as u64;
    match tf {
        Timeframe::M1
        | Timeframe::M5
        | Timeframe::M15
        | Timeframe::M30
        | Timeframe::H1
        | Timeframe::H2
        | Timeframe::H4
        | Timeframe::H6
        | Timeframe::H8
        | Timeframe::H12
        | Timeframe::D1
        | Timeframe::D3 => {
            let period_secs = (tf.duration_ms() / 1_000) as u64;
            let remainder = ts % period_secs;
            if remainder == 0 {
                0
            } else {
                period_secs - remainder
            }
        }
        Timeframe::W1 => {
            let weekday = u64::from(now.weekday().num_days_from_monday());
            let secs = u64::from(now.num_seconds_from_midnight());
            if weekday == 0 && secs == 0 {
                0
            } else if weekday == 0 {
                7 * SECONDS_PER_DAY - secs
            } else {
                (7 - weekday) * SECONDS_PER_DAY - secs
            }
        }
        Timeframe::MOS1 => {
            if now.day() == 1 && now.num_seconds_from_midnight() == 0 {
                return 0;
            }
            let (next_year, next_month) = if now.month() == 12 {
                (now.year() + 1, 1)
            } else {
                (now.year(), now.month() + 1)
            };
            let next_month_start = Utc
                .with_ymd_and_hms(next_year, next_month, 1, 0, 0, 0)
                .unwrap();
            let diff = next_month_start.signed_duration_since(now).num_seconds();
            diff.max(0) as u64
        }
    }
}

/// Finds the minimum non-zero seconds until the next candle close for `tfs`.
pub fn next_close_across_tfs(tfs: &[Timeframe], now: DateTime<Utc>) -> Option<(u64, Timeframe)> {
    tfs.iter()
        .map(|tf| (seconds_until_next_close(tf, now), *tf))
        .filter(|(secs, _)| *secs > 0)
        .min_by_key(|(secs, _)| *secs)
}

/// Default forward I-Ching horizon bar count for a timeframe (`10` for `1m`–`3d`, `5` for `1w`, `2` for `1M`).
pub const fn default_iching_horizon_bars(tf: Timeframe) -> usize {
    match tf {
        Timeframe::W1 => 5,
        Timeframe::MOS1 => 2,
        Timeframe::M1
        | Timeframe::M5
        | Timeframe::M15
        | Timeframe::M30
        | Timeframe::H1
        | Timeframe::H2
        | Timeframe::H4
        | Timeframe::H6
        | Timeframe::H8
        | Timeframe::H12
        | Timeframe::D1
        | Timeframe::D3 => 10,
    }
}

/// Computes the scheduled exclusive close timestamp (in Unix ms) relative to `bar_open_ms`.
///
/// Monthly bars advance by one calendar month, clamping day-of-month (e.g. Jan 31 -> Feb 28/29).
pub fn bar_scheduled_close_ms(bar_open_ms: i64, tf: Timeframe) -> Option<i64> {
    if tf == Timeframe::MOS1 {
        let open = Utc.timestamp_millis_opt(bar_open_ms).single()?;
        let next_month = open.checked_add_months(Months::new(1))?;
        return Some(next_month.timestamp_millis());
    }
    bar_open_ms.checked_add(tf.duration_ms())
}

/// Aligns a UTC instant down to the opening timestamp (Unix ms) of its containing `tf` bar.
pub fn align_bar_open_ms(instant: DateTime<Utc>, tf: Timeframe) -> i64 {
    match tf {
        Timeframe::W1 => {
            let days_since_mon = i64::from(instant.weekday().num_days_from_monday());
            let midnight = instant
                .date_naive()
                .and_hms_opt(0, 0, 0)
                .expect("midnight is valid");
            let aligned = Utc.from_utc_datetime(&midnight) - chrono::Duration::days(days_since_mon);
            aligned.timestamp_millis()
        }
        Timeframe::MOS1 => {
            let first = Utc
                .with_ymd_and_hms(instant.year(), instant.month(), 1, 0, 0, 0)
                .single()
                .expect("1st of month midnight is valid");
            first.timestamp_millis()
        }
        _ => {
            let step = tf.duration_ms();
            instant.timestamp_millis().div_euclid(step) * step
        }
    }
}

/// Generates `count` contiguous half-open future bar intervals `[open, close)` strictly after `last_observed_open_ms`.
pub fn iching_forecast_horizon(
    last_observed_open_ms: i64,
    tf: Timeframe,
    count: usize,
) -> Vec<(i64, i64)> {
    let mut bars = Vec::with_capacity(count);
    let Some(mut open) = bar_scheduled_close_ms(last_observed_open_ms, tf) else {
        return bars;
    };
    for _ in 0..count {
        let Some(close) = bar_scheduled_close_ms(open, tf) else {
            break;
        };
        bars.push((open, close));
        open = close;
    }
    bars
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn m5_uses_300_seconds_not_120() {
        let m5_close = Utc.with_ymd_and_hms(2025, 7, 6, 10, 5, 0).unwrap();
        let m2_mark = Utc.with_ymd_and_hms(2025, 7, 6, 10, 2, 0).unwrap();
        assert!(is_closing_timeframe(&Timeframe::M5, m5_close, None).unwrap());
        assert!(!is_closing_timeframe(&Timeframe::M5, m2_mark, None).unwrap());
    }

    #[test]
    fn weekly_and_monthly_reject_24h_off_false_positives() {
        let tol = Some(Duration::from_secs(60));
        // Monday 23:59:59 is NOT weekly close; Monday 00:00:30 IS.
        let mon_late = Utc.with_ymd_and_hms(2025, 7, 7, 23, 59, 59).unwrap();
        let mon_early = Utc.with_ymd_and_hms(2025, 7, 7, 0, 0, 30).unwrap();
        let sun_late = Utc.with_ymd_and_hms(2025, 7, 6, 23, 59, 30).unwrap();
        let sun_early = Utc.with_ymd_and_hms(2025, 7, 6, 0, 0, 10).unwrap();
        assert!(!is_closing_timeframe(&Timeframe::W1, mon_late, tol).unwrap());
        assert!(!is_closing_timeframe(&Timeframe::W1, sun_early, tol).unwrap());
        assert!(is_closing_timeframe(&Timeframe::W1, mon_early, tol).unwrap());
        assert!(is_closing_timeframe(&Timeframe::W1, sun_late, tol).unwrap());

        // 1st 23:59:59 and last-day 00:00:10 are NOT monthly closes.
        let first_late = Utc.with_ymd_and_hms(2025, 7, 1, 23, 59, 59).unwrap();
        let last_early = Utc.with_ymd_and_hms(2025, 7, 31, 0, 0, 10).unwrap();
        let last_late = Utc.with_ymd_and_hms(2025, 7, 31, 23, 59, 30).unwrap();
        assert!(!is_closing_timeframe(&Timeframe::MOS1, first_late, tol).unwrap());
        assert!(!is_closing_timeframe(&Timeframe::MOS1, last_early, tol).unwrap());
        assert!(is_closing_timeframe(&Timeframe::MOS1, last_late, tol).unwrap());
    }

    #[test]
    fn monthly_seconds_until_next_close_handles_boundary() {
        let boundary = Utc.with_ymd_and_hms(2025, 7, 1, 0, 0, 0).unwrap();
        assert_eq!(seconds_until_next_close(&Timeframe::MOS1, boundary), 0);

        let mid_month = Utc.with_ymd_and_hms(2025, 7, 15, 12, 0, 0).unwrap();
        assert!(seconds_until_next_close(&Timeframe::MOS1, mid_month) > 0);
    }

    #[test]
    fn monthly_scheduled_close_clamps_day_across_leap_and_non_leap_february() {
        let jan31_2024 = Utc
            .with_ymd_and_hms(2024, 1, 31, 0, 0, 0)
            .unwrap()
            .timestamp_millis();
        let feb29_2024 = Utc
            .with_ymd_and_hms(2024, 2, 29, 0, 0, 0)
            .unwrap()
            .timestamp_millis();
        assert_eq!(
            bar_scheduled_close_ms(jan31_2024, Timeframe::MOS1),
            Some(feb29_2024)
        );

        let jan31_2025 = Utc
            .with_ymd_and_hms(2025, 1, 31, 0, 0, 0)
            .unwrap()
            .timestamp_millis();
        let feb28_2025 = Utc
            .with_ymd_and_hms(2025, 2, 28, 0, 0, 0)
            .unwrap()
            .timestamp_millis();
        assert_eq!(
            bar_scheduled_close_ms(jan31_2025, Timeframe::MOS1),
            Some(feb28_2025)
        );
    }

    #[test]
    fn forecast_horizon_is_contiguous_and_alignment_floors_boundaries() {
        let dt = Utc.with_ymd_and_hms(2026, 12, 6, 14, 23, 45).unwrap();
        let aligned_4h = align_bar_open_ms(dt, Timeframe::H4);
        assert_eq!(
            aligned_4h,
            Utc.with_ymd_and_hms(2026, 12, 6, 12, 0, 0)
                .unwrap()
                .timestamp_millis()
        );
        let horizon = iching_forecast_horizon(aligned_4h, Timeframe::H4, 10);
        assert_eq!(horizon.len(), 10);
        assert_eq!(horizon[0].0, aligned_4h + Timeframe::H4.duration_ms());
        for pair in horizon.windows(2) {
            assert_eq!(pair[0].1, pair[1].0);
        }

        // Sunday Dec 6 2026 -> Monday Nov 30 2026 00:00 UTC
        let aligned_w1 = align_bar_open_ms(dt, Timeframe::W1);
        assert_eq!(
            aligned_w1,
            Utc.with_ymd_and_hms(2026, 11, 30, 0, 0, 0)
                .unwrap()
                .timestamp_millis()
        );
        // Monthly -> Dec 1 2026 00:00 UTC
        let aligned_m1 = align_bar_open_ms(dt, Timeframe::MOS1);
        assert_eq!(
            aligned_m1,
            Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0)
                .unwrap()
                .timestamp_millis()
        );
    }
}
