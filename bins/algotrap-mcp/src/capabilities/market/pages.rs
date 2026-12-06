//! Bound each MCP text block without splitting a reading or changing its calculation depth.

use serde_json::{Value, json};

const MAX_TEXT_BYTES: usize = 20 * 1024;
const NARROW: &str = "Candle reading cannot fit in one tool response. Retry with one timeframe and a smaller last_rows; keep limit unchanged.";
const MORE_TIMEFRAMES: &str = "Repeat this tool with timeframes=remaining_timeframes and all other arguments unchanged. Compare fetched_at_ms before combining readings from the same series.";

pub(super) fn model_page(mut output: Value) -> Result<String, &'static str> {
    if let Some(text) = bounded(&output) {
        return Ok(text);
    }
    let Some(Value::Array(frames)) = output.get_mut("frames").map(Value::take) else {
        return Err(NARROW);
    };
    output["continuation"] = json!(MORE_TIMEFRAMES);
    for shown in (1..frames.len()).rev() {
        output["frames"] = Value::Array(frames[..shown].to_vec());
        output["remaining_timeframes"] = frames[shown..]
            .iter()
            .map(|frame| frame["timeframe"].clone())
            .collect();
        if let Some(text) = bounded(&output) {
            return Ok(text);
        }
    }
    Err(NARROW)
}

fn bounded(output: &Value) -> Option<String> {
    let text = output.to_string();
    (text.len() <= MAX_TEXT_BYTES).then_some(text)
}

#[cfg(test)]
#[path = "pages_tests.rs"]
mod tests;
