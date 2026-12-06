//! Native raw-tool schema, focused row projection and bounded model output checks.

use super::*;
use serde_json::{Value, json};

fn arguments() -> BarsArguments {
    BarsArguments {
        symbol: " BTC-USDT ".into(),
        timeframe: Timeframe::M1,
        limit: 2,
        last_rows: 2,
        skip_rows: 0,
        include_forming: false,
        parent: None,
    }
}

fn candle(time: i64) -> Kline {
    Kline {
        open: 1.25,
        high: 2.5,
        low: -0.5,
        close: 1.75,
        volume: 12.0,
        time,
        adjclose: Some(1.5),
    }
}

fn result_text(result: &CallToolResult) -> String {
    assert_eq!(result.content.len(), 1);
    assert!(result.structured_content.is_none());
    let block = serde_json::to_value(&result.content[0]).unwrap();
    assert_eq!(block["type"], "text");
    block["text"].as_str().unwrap().to_owned()
}

fn render(input: BarsArguments, batch: &CandleBatch) -> CallToolResult {
    batch_result(&validate_arguments(input).unwrap(), batch).unwrap()
}

fn result_payload(result: &CallToolResult) -> Value {
    assert_eq!(result.is_error, Some(false));
    serde_json::from_str(&result_text(result)).unwrap()
}

fn utc_ms(stamp: &Value) -> i64 {
    let stamp = stamp.as_str().unwrap();
    assert!(stamp.ends_with('Z'));
    chrono::DateTime::parse_from_rfc3339(stamp)
        .unwrap()
        .timestamp_millis()
}

fn assert_closed_bar(row: &Value, bar: &Kline, span_ms: i64) {
    assert_eq!(utc_ms(&row["open_utc"]), bar.time);
    assert_eq!(utc_ms(&row["close_utc"]), bar.time + span_ms);
    assert_eq!(row["state"], "closed");
    let mut values = serde_json::to_value(bar).unwrap();
    values.as_object_mut().unwrap().remove("time");
    let values = values.as_object().unwrap();
    assert_eq!(row.as_object().unwrap().len(), 3 + values.len());
    for (name, value) in values {
        assert_eq!(&row[name.as_str()], value, "{name}");
    }
}

#[test]
fn native_arguments_require_only_symbol_and_a_canonical_interval_if_supplied() {
    let defaults: BarsArguments = serde_json::from_value(json!({"symbol":" BTC-USDT "})).unwrap();
    assert_eq!(defaults.timeframe, Timeframe::H4);
    assert_eq!(defaults.limit, MAX_LIMIT);
    assert_eq!(defaults.last_rows, 1);
    assert_eq!(defaults.skip_rows, 0);
    assert!(!defaults.include_forming);
    assert!(defaults.parent.is_none());
    assert!(validate_arguments(defaults).is_ok());

    for invalid in [
        json!({"timeframe":"1m","limit":1}),
        json!({"symbol":"BTC-USDT","extra":true}),
        json!({"symbol":"BTC-USDT","timeframe":"60s"}),
        json!({"symbol":"BTC-USDT","parent":["4h","2026-12-03T08:00:00Z"]}),
        json!({"symbol":"BTC-USDT","parent":null}),
        json!({"symbol":"BTC-USDT","timeframe":null}),
        json!({"symbol":"BTC-USDT","limit":-1}),
        json!({"symbol":"BTC-USDT","limit":1.5}),
        json!({"symbol":"BTC-USDT","limit":null}),
    ] {
        assert!(serde_json::from_value::<BarsArguments>(invalid).is_err());
    }
    for timeframe in Timeframe::ALL_CANONICAL {
        let parsed: BarsArguments = serde_json::from_value(json!({
            "symbol":"BTC-USDT","timeframe":timeframe,"limit":1
        }))
        .unwrap();
        assert_eq!(parsed.timeframe.to_string(), *timeframe);
    }
}

#[test]
fn schema_reuses_canonical_interval_and_selection_bounds() {
    let schema = serde_json::to_value(schemars::schema_for!(BarsArguments)).unwrap();
    let properties = &schema["properties"];
    assert_eq!(schema["required"], json!(["symbol"]));
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(properties["symbol"]["minLength"], 1);
    assert_eq!(
        properties["timeframe"]["enum"],
        json!(Timeframe::ALL_CANONICAL)
    );
    assert_eq!(properties["timeframe"]["default"], "4h");
    assert_eq!(properties["limit"]["minimum"], 1);
    assert_eq!(properties["limit"]["maximum"], MAX_LIMIT);
    assert_eq!(properties["limit"]["default"], MAX_LIMIT);
    assert_eq!(properties["last_rows"]["minimum"], 1);
    assert_eq!(properties["last_rows"]["maximum"], MAX_LAST_ROWS);
    assert_eq!(properties["last_rows"]["default"], 1);
    assert_eq!(properties["skip_rows"]["minimum"], 0);
    assert_eq!(properties["skip_rows"]["maximum"], MAX_SKIP_ROWS);
    assert_eq!(properties["skip_rows"]["default"], 0);
    assert_eq!(properties["include_forming"]["default"], false);
}

#[test]
fn semantic_input_checks_never_normalize_symbol_or_widen_explicit_limit() {
    for symbol in ["", " ", "\t\r\n", "\u{2003}"] {
        let input = BarsArguments {
            symbol: symbol.into(),
            ..arguments()
        };
        assert!(validate_arguments(input).is_err());
    }
    for limit in [0, MAX_LIMIT + 1, u32::MAX] {
        let input = BarsArguments {
            limit,
            ..arguments()
        };
        assert!(validate_arguments(input).is_err());
    }
    for limit in [1, MAX_LIMIT] {
        let input = BarsArguments {
            limit,
            ..arguments()
        };
        let query = validate_arguments(input).unwrap();
        assert_eq!(query.limit, limit);
        assert_eq!(query.symbol.as_bytes(), b" BTC-USDT ");
    }
    for (last_rows, skip_rows) in [(0, 0), (MAX_LAST_ROWS + 1, 0), (1, MAX_SKIP_ROWS + 1)] {
        let input = BarsArguments {
            last_rows,
            skip_rows,
            ..arguments()
        };
        assert!(validate_arguments(input).is_err());
    }
    for parent in [
        json!({"timeframe":"1m","open_utc":"1970-01-01T08:00:00Z"}),
        json!({"timeframe":"4h","open_utc":"1970-01-01T08:00:00+00:00"}),
    ] {
        let input = BarsArguments {
            parent: Some(serde_json::from_value(parent).unwrap()),
            ..arguments()
        };
        assert!(validate_arguments(input).is_err());
    }
}

#[test]
fn complete_native_text_preserves_parent_scope_and_domain_values() {
    const HOUR: i64 = 3_600_000;
    let input = serde_json::from_value(json!({
        "symbol":" BTC-USDT ", "timeframe":"1h", "limit":220, "last_rows":4,
        "include_forming":true,
        "parent":{"timeframe":"4h","open_utc":"1970-01-01T08:00:00Z"}
    }))
    .unwrap();
    let batch = CandleBatch {
        fetched_at_ms: 12 * HOUR,
        bars: vec![
            candle(7 * HOUR),
            candle(8 * HOUR),
            candle(9 * HOUR),
            Kline {
                open: 0.00000017,
                adjclose: None,
                ..candle(11 * HOUR)
            },
            candle(12 * HOUR),
        ],
    };
    let payload = result_payload(&render(input, &batch));
    assert_eq!(payload.as_object().unwrap().len(), 7);
    assert_eq!(payload["symbol"], " BTC-USDT ");
    assert_eq!(payload["timeframe"], "1h");
    assert_eq!(payload["fetched_at_ms"].as_i64(), Some(batch.fetched_at_ms));
    assert_eq!(payload["parent"]["timeframe"], "4h");
    assert_eq!(utc_ms(&payload["parent"]["open_utc"]), 8 * HOUR);
    assert_eq!(utc_ms(&payload["parent"]["close_utc"]), 12 * HOUR);
    assert_eq!(
        payload["counts"],
        json!({"limit":220,"fetched":5,"requested":4,"available":3,"shown":3})
    );
    let coverage = &payload["coverage"];
    assert_eq!(coverage["slots"], 4);
    assert_eq!(coverage["eligible_slots"], 4);
    let missing = coverage["missing"].as_array().unwrap();
    assert_eq!(missing.len(), 1);
    assert_eq!(utc_ms(&missing[0]["open_utc"]), 10 * HOUR);
    assert_eq!(missing[0]["reason"], "absent_from_snapshot");
    let rows = payload["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for (row, bar) in rows.iter().zip(&batch.bars[1..4]) {
        assert_closed_bar(row, bar, HOUR);
    }
}

#[test]
fn empty_and_equal_time_bars_are_serialized_unchanged() {
    let empty = CandleBatch {
        bars: vec![],
        fetched_at_ms: 0,
    };
    let payload = result_payload(&render(arguments(), &empty));
    assert_eq!(payload["parent"], Value::Null);
    assert_eq!(
        payload["counts"],
        json!({"limit":2,"fetched":0,"requested":2,"available":0,"shown":0})
    );
    assert_eq!(payload["rows"], json!([]));
    let tied = candle(1);
    let different = Kline {
        close: 1.5,
        volume: 11.0,
        ..tied
    };
    let mut batch = CandleBatch {
        fetched_at_ms: 60_001,
        bars: vec![candle(0), tied, tied, candle(60_001)],
    };
    for (second, include_forming, skip_rows, available) in
        [(tied, false, 0, 3), (different, true, 1, 4)]
    {
        batch.bars[2] = second;
        let input = BarsArguments {
            limit: 4,
            include_forming,
            skip_rows,
            ..arguments()
        };
        let payload = result_payload(&render(input, &batch));
        assert!(payload.get("coverage").is_none());
        assert_eq!(
            payload["counts"],
            json!({"limit":4,"fetched":4,"requested":2,"available":available,"shown":2})
        );
        let rows = payload["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        for (row, bar) in rows.iter().zip(&batch.bars[1..3]) {
            assert_closed_bar(row, bar, 60_000);
        }
    }
}

#[test]
fn complete_text_or_safe_tool_error_at_the_utf8_limit() {
    let message = "BingX bars failed; typed upstream status unknown";
    let result = tool_error(message.into());
    assert_eq!(result.is_error, Some(true));
    assert_eq!(result_text(&result), message);

    let batch = CandleBatch {
        bars: vec![candle(0)],
        fetched_at_ms: 60_000,
    };
    let output = |symbol: String| {
        render(
            BarsArguments {
                symbol,
                ..arguments()
            },
            &batch,
        )
    };
    let additional = 20_480 - result_text(&output("a".into())).len();
    let mut symbol = format!(
        "a{}{}",
        "é".repeat(additional / 2),
        "a".repeat(additional % 2)
    );
    let result = output(symbol.clone());
    assert_eq!(result_text(&result).len(), 20_480);
    assert_eq!(result_payload(&result)["symbol"], symbol);
    symbol.push('a');
    let error = output(symbol);
    assert_eq!(error.is_error, Some(true));
    assert_eq!(result_text(&error), NARROW);
}
