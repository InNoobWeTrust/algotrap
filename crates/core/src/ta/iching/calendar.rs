//! CST+08 calendar adapter for `cst-utc8-fixed-v1`.

use super::plum_blossom::PlumBlossomInput;
use super::types::LeapMonthPolicy;
use crate::{CoreError, CoreResult};
use chrono::{Datelike, FixedOffset, Timelike};

const CST_OFFSET_SECS: i32 = 8 * 3600;

pub(crate) fn to_local_datetime(
    dt: chrono::DateTime<chrono::Utc>,
) -> (chrono::NaiveDate, chrono::NaiveTime) {
    let offset = FixedOffset::east_opt(CST_OFFSET_SECS).expect("UTC+08:00 is valid");
    let local = dt.with_timezone(&offset);
    (local.date_naive(), local.time())
}

pub(crate) fn hour_branch(time: chrono::NaiveTime) -> u8 {
    let branch = time.hour().div_ceil(2) % 12 + 1;
    u8::try_from(branch).unwrap_or(1)
}

pub(crate) fn year_branch(year: i32) -> CoreResult<u8> {
    if !(1..=9999).contains(&year) {
        return Err(CoreError::Validation(format!(
            "year {year} is out of supported range 1..=9999"
        )));
    }
    let branch = (year - 4).rem_euclid(12) + 1;
    Ok(u8::try_from(branch).unwrap_or(1))
}

pub(crate) fn to_plum_blossom_input(
    dt: chrono::DateTime<chrono::Utc>,
    policy: LeapMonthPolicy,
) -> CoreResult<PlumBlossomInput> {
    let (date, time) = to_local_datetime(dt);
    let solar = lunar_lite::SolarDate {
        year: date.year(),
        month: u8::try_from(date.month()).unwrap_or(12),
        day: u8::try_from(date.day()).unwrap_or(1),
    };
    let lunar =
        lunar_lite::solar_to_lunar(solar).map_err(|err| CoreError::Validation(err.to_string()))?;
    if matches!(policy, LeapMonthPolicy::Reject) && lunar.is_leap_month {
        return Err(CoreError::Validation(
            "date falls in a leap month and LeapMonthPolicy::Reject is active".into(),
        ));
    }
    Ok(PlumBlossomInput {
        year_branch: year_branch(lunar.year)?,
        lunar_month: lunar.month,
        lunar_day: lunar.day,
        hour_branch: hour_branch(time),
    })
}
