//! Public Plum Blossom signal calculation.

use super::calendar;
use super::plum_blossom;
use super::types::{IchingSignal, LeapMonthPolicy};
use crate::CoreResult;
use chrono::{DateTime, Utc};

/// Plum Blossom I-Ching signal with default leap-month policy (`Reject`).
pub fn plum_blossom_signal(datetime: DateTime<Utc>) -> CoreResult<IchingSignal> {
    plum_blossom_signal_with_policy(datetime, LeapMonthPolicy::Reject)
}

/// Plum Blossom I-Ching signal with explicit leap-month policy.
pub fn plum_blossom_signal_with_policy(
    datetime: DateTime<Utc>,
    policy: LeapMonthPolicy,
) -> CoreResult<IchingSignal> {
    let input = calendar::to_plum_blossom_input(datetime, policy)?;
    let channels = plum_blossom::compute_channels(input)?;
    Ok(IchingSignal {
        original: channels.original,
        transformed: Some(channels.transformed),
        mutual: channels.mutual,
        moving_line: Some(channels.moving_line),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn lunar_new_year_2024_matches_plum_blossom_fixture() {
        let dt = Utc.with_ymd_and_hms(2024, 2, 10, 0, 0, 0).unwrap();
        let signal = plum_blossom_signal(dt).unwrap();
        assert_eq!(signal.original.hexagram(), 33);
        assert_eq!(signal.original.energy(), 1.5);
        assert_eq!(signal.transformed.unwrap().hexagram(), 32);
        assert_eq!(signal.transformed.unwrap().energy(), 0.5);
        assert_eq!(signal.mutual.hexagram(), 0);
        assert_eq!(signal.moving_line, Some(6));
    }

    #[test]
    fn leap_month_policy_rejects_or_allows_2020_leap_date() {
        let dt = Utc.with_ymd_and_hms(2020, 5, 23, 4, 0, 0).unwrap();
        assert!(plum_blossom_signal_with_policy(dt, LeapMonthPolicy::Reject).is_err());
        assert!(plum_blossom_signal_with_policy(dt, LeapMonthPolicy::Allow).is_ok());
    }
}
