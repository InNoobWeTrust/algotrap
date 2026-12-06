use serde_json::{Value, json};

use super::{MAX_TEXT_BYTES, model_page};

#[test]
fn preserves_the_exact_payload_up_to_the_utf8_byte_limit() {
    let mut input = json!({"symbol": "", "frames": [{"timeframe": "4h", "rows": []}]});
    let space = MAX_TEXT_BYTES - input.to_string().len();
    let symbol = format!("{}{}", "é".repeat(space / 2), "x".repeat(space % 2));
    input["symbol"] = json!(symbol);
    let original = input.to_string();
    assert_eq!(original.len(), MAX_TEXT_BYTES);
    assert_eq!(model_page(input.clone()).unwrap(), original);

    input["symbol"] = json!(format!("{symbol}x"));
    let error = model_page(input).unwrap_err();
    assert!(error.contains("last_rows"));
    assert!(!error.contains(&symbol));
}

#[test]
fn eight_timeframes_reassemble_as_complete_ordered_frames() {
    let frames = ["1h", "15m", "4h", "1d", "5m", "12h", "1w", "1M"]
        .map(|tf| json!({"timeframe":tf, "rows":[{"reading": "z".repeat(4_000)}]}));
    let mut start = 0;
    while start < frames.len() {
        let input = json!({"symbol":"BTC-USDT","frames":&frames[start..]});
        let text = model_page(input).unwrap();
        assert!(text.len() <= MAX_TEXT_BYTES);
        let page: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(page["symbol"], "BTC-USDT");
        let shown = page["frames"].as_array().unwrap();
        assert!(!shown.is_empty());
        let end = start + shown.len();
        assert_eq!(shown, &frames[start..end]);
        if end < frames.len() {
            let rest: Vec<_> = frames[end..].iter().map(|f| &f["timeframe"]).collect();
            assert_eq!(page["remaining_timeframes"], json!(rest));
            assert!(page["continuation"].as_str().unwrap().contains("unchanged"));
        } else {
            assert!(page.get("remaining_timeframes").is_none());
        }
        start = end;
    }
}
