//! Focused-read window and parent-slot alignment checks.

use super::*;
use algotrap_core::model::Kline;
use serde_json::{json, to_value};

const HOUR: i64 = 3_600_000;

fn batch(opens: impl IntoIterator<Item = i64>, fetched_at_ms: i64) -> CandleBatch {
    let bars = opens
        .into_iter()
        .map(|time| Kline {
            time,
            open: 1.0,
            high: 2.0,
            low: 0.5,
            close: 1.5,
            volume: 1.0,
            adjclose: None,
        })
        .collect();
    CandleBatch {
        bars,
        fetched_at_ms,
    }
}

fn parent(timeframe: Timeframe, open_utc: &str) -> Option<ParentRef> {
    Some(ParentRef::Candle {
        timeframe,
        open_utc: open_utc.into(),
    })
}

#[test]
fn exact_close_and_forming_are_relative_to_the_snapshot() {
    let snapshot = batch([0, HOUR], HOUR);
    let closed = ReadWindow::new(2, 0, false, None).unwrap();
    let selected = select_window("BTC-USDT", Timeframe::H1, 8, &snapshot, &closed).unwrap();
    assert_eq!(selected.rows.len(), 1);
    assert_eq!(selected.rows[0].source_index, 0);
    assert_eq!(
        to_value(&selected.rows[0].stamp).unwrap(),
        json!({
            "open_utc": "1970-01-01T00:00:00Z", "close_utc": "1970-01-01T01:00:00Z", "state": "closed"
        })
    );
    let meta = to_value(selected.meta).unwrap();
    assert_eq!(meta["fetched_at_ms"], HOUR);
    assert_eq!(meta["parent"], json!(null));
    assert!(meta.get("coverage").is_none());

    let forming = ReadWindow::new(1, 0, true, None).unwrap();
    let selected = select_window("BTC-USDT", Timeframe::H1, 8, &snapshot, &forming).unwrap();
    assert_eq!(selected.rows[0].source_index, 1);
    assert_eq!(selected.rows[0].stamp.state, RowState::Forming);
}

#[test]
fn calendar_month_keeps_observed_week_phase_and_uncovered_edges() {
    let stamped = |raw| parse_parent_open(raw).unwrap();
    let opens = [
        "2028-02-04T00:00:00Z",
        "2028-02-11T00:00:00Z",
        "2028-02-18T00:00:00Z",
        "2028-02-25T00:00:00Z",
    ];
    let snapshot = batch(opens.map(stamped), stamped("2028-03-01T00:00:00Z"));
    let window =
        ReadWindow::new(4, 0, true, parent(Timeframe::MOS1, "2028-02-01T00:00:00Z")).unwrap();
    let selected = select_window("BTC-USDT", Timeframe::W1, 8, &snapshot, &window).unwrap();
    assert_eq!(selected.rows.len(), 3);
    assert_eq!(selected.rows[2].stamp.close_utc, "2028-02-25T00:00:00Z");
    let meta = to_value(selected.meta).unwrap();
    assert_eq!(meta["parent"]["close_utc"], "2028-03-01T00:00:00Z");
    assert_eq!(
        meta["coverage"],
        json!({
            "phase": "observed", "slots": 3, "eligible_slots": 3, "missing": [], "uncovered_edges": [
                {"open_utc":"2028-02-01T00:00:00Z", "close_utc":"2028-02-04T00:00:00Z"},
                {"open_utc":"2028-02-25T00:00:00Z", "close_utc":"2028-03-01T00:00:00Z"}
            ]
        })
    );
}

#[test]
fn parent_slices_slots_before_lookup_without_hiding_duplicate_opens() {
    let window =
        ReadWindow::new(2, 1, false, parent(Timeframe::H4, "1970-01-01T08:00:00Z")).unwrap();
    let snapshot = batch([8, 9, 11, 12].map(|h| h * HOUR), 13 * HOUR);
    let selected = select_window("BTC-USDT", Timeframe::H1, 8, &snapshot, &window).unwrap();
    assert_eq!(selected.rows.len(), 1); // The selected slots are 09Z and 10Z, not 08Z and 09Z.
    assert_eq!(selected.rows[0].source_index, 1);
    let meta = to_value(selected.meta).unwrap();
    assert_eq!(
        meta["counts"],
        json!({"limit":8, "fetched":4, "requested":2, "available":3, "shown":1})
    );
    assert_eq!(meta["coverage"]["eligible_slots"], 4);
    assert_eq!(
        meta["coverage"]["missing"],
        json!([{"open_utc":"1970-01-01T10:00:00Z", "reason":"absent_from_snapshot"}])
    );

    let ties = batch([8, 9, 9, 11].map(|h| h * HOUR), 13 * HOUR);
    assert!(
        select_window("BTC-USDT", Timeframe::H1, 8, &ties, &window)
            .unwrap_err()
            .contains("duplicate opens")
    );
    let unanchored = ReadWindow::new(2, 1, false, None).unwrap();
    let selected = select_window("BTC-USDT", Timeframe::H1, 8, &ties, &unanchored).unwrap();
    assert_eq!(
        selected
            .rows
            .iter()
            .map(|row| row.source_index)
            .collect::<Vec<_>>(),
        [1, 2]
    );
    assert_eq!(to_value(selected.meta).unwrap()["counts"]["available"], 4);
}
