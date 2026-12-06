//! Checked UTC endpoints and reversible millisecond stamps for candle spans.

use algotrap_core::model::Timeframe;
use chrono::{DateTime, Datelike, Months, NaiveTime, SecondsFormat, TimeDelta, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub(super) struct Span {
    #[serde(rename = "open_utc")]
    pub(super) open: DateTime<Utc>,
    #[serde(rename = "close_utc")]
    pub(super) close: DateTime<Utc>,
}

impl Span {
    pub(super) fn candle(tf: Timeframe, open_ms: i64) -> Result<Self, &'static str> {
        let open = moment(open_ms)?;
        let close = match fixed_ms(tf) {
            Some(step) => open.checked_add_signed(TimeDelta::milliseconds(step)),
            None if open.day() == 1 && open.time() == NaiveTime::MIN => {
                open.checked_add_months(Months::new(1))
            }
            None => return Err("1M open must be the first of the month at midnight UTC"),
        }
        .filter(rfc3339_year)
        .ok_or("close endpoint is outside the RFC3339 UTC range")?;
        Ok(Self { open, close })
    }
}

pub fn utc_stamp(open_ms: i64) -> Result<String, String> {
    Ok(render(moment(open_ms)?))
}

pub(super) fn parse_parent_open(raw: &str) -> Result<i64, &'static str> {
    const INVALID: &str =
        "parent.open_utc must be an RFC3339 Z timestamp with at most millisecond precision";
    let utc = raw.strip_suffix('Z').ok_or(INVALID)?;
    if !matches!(utc.as_bytes().get(10).copied(), Some(b'T' | b't'))
        || utc
            .split_once('.')
            .is_some_and(|(_, fraction)| fraction.len() > 3)
    {
        return Err(INVALID);
    }
    let parsed = DateTime::parse_from_rfc3339(raw).map_err(|_| INVALID)?;
    // Chrono accepts leap seconds; Unix milliseconds cannot preserve that identity.
    if parsed.timestamp_subsec_nanos() >= 1_000_000_000 {
        return Err(INVALID);
    }
    Ok(parsed.timestamp_millis())
}

pub(super) fn fixed_ms(tf: Timeframe) -> Option<i64> {
    (tf != Timeframe::MOS1).then_some(tf.weight() as i64 * 60_000)
}

pub(super) fn moment(ms: i64) -> Result<DateTime<Utc>, &'static str> {
    DateTime::from_timestamp_millis(ms)
        .filter(rfc3339_year)
        .ok_or("timestamp is outside the RFC3339 UTC range")
}

fn rfc3339_year(moment: &DateTime<Utc>) -> bool {
    (0..=9999).contains(&moment.year())
}

pub(super) fn render(moment: DateTime<Utc>) -> String {
    moment.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}
