//! CLI subcommand `render-chart`: accepts a JSON request (arg or stdin) and renders standalone fixed chart HTML and snapshots per timeframe as JSON.

use std::collections::BTreeMap;
use std::io::Read;

use algotrap_core::exchange::bingx::{BingXClient, MAX_LIMIT};
use algotrap_core::indicators::{
    GapZoneConfig, IchingBarRow, IndicatorPeriods, IndicatorRow, RiskProfile, build_chart_rows,
    compute_iching_forecast, compute_iching_trajectory, compute_indicators,
    extract_recent_gap_zones,
};
use algotrap_core::model::{Kline, Timeframe};
use algotrap_core::ta::iching::{IchingForecastBar, find_next_cycle_shift, format_cycle_summary};
use chartlib::{
    DatasetKey, DocumentKind, FIXED_DOCUMENT_SCHEMA_VERSION, FixedChartDocument,
    InteractiveDataset, forecast_records_from_bars, render_fixed_html,
};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RenderChartRequest {
    symbol: String,
    #[serde(default = "default_timeframes")]
    timeframes: Vec<Timeframe>,
    #[serde(default)]
    sl_percent: Option<f64>,
    #[serde(default)]
    tol_percent: Option<f64>,
    #[serde(default = "default_limit")]
    limit: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
struct TimeframeSnapshot {
    timeframe: String,
    open_utc: String,
    bars: usize,
    close: f64,
    ema200: Option<f64>,
    atr_percent: Option<f64>,
    rssi: Option<f64>,
    structure_power: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    iching_summary: Option<String>,
}

fn default_timeframes() -> Vec<Timeframe> {
    vec![Timeframe::H4]
}

const fn default_limit() -> u32 {
    MAX_LIMIT
}

pub async fn run(raw_args: &[String]) -> Result<(), String> {
    let input = match raw_args {
        [] => {
            let mut buf = String::new();
            std::io::stdin()
                .read_to_string(&mut buf)
                .map_err(|e| format!("failed to read JSON request from stdin: {e}"))?;
            buf
        }
        [single] => single.clone(),
        _ => return Err("usage: algotrap-mcp render-chart <json-request>".into()),
    };

    let (req, risk) = parse_and_validate_request(&input)?;
    let client = BingXClient::default();
    let periods = IndicatorPeriods::default();
    let gaps = GapZoneConfig::default();
    let mut charts = BTreeMap::new();
    let mut snapshots = BTreeMap::new();
    let now_ms = Utc::now().timestamp_millis();

    for tf in req.timeframes {
        let klines = client
            .get_futures_klines(&req.symbol, &tf, req.limit)
            .await
            .map_err(|e| format!("failed to fetch {} {}: {e}", req.symbol, tf))?;
        if klines.is_empty() {
            return Err(format!(
                "BingX returned zero bars for {} {}",
                req.symbol, tf
            ));
        }

        let indicators =
            compute_indicators(&klines, None, &periods, &gaps, risk, true).map_err(|e| {
                format!(
                    "indicator calculation failed for {} {}: {e}",
                    req.symbol, tf
                )
            })?;
        let iching = compute_iching_trajectory(&klines, tf)
            .map_err(|e| format!("iching calculation failed for {} {}: {e}", req.symbol, tf))?;
        let last_open_ms = klines
            .last()
            .ok_or_else(|| format!("BingX returned zero bars for {} {}", req.symbol, tf))?
            .time;
        let forecast_bars = compute_iching_forecast(last_open_ms, tf, None)
            .map_err(|e| format!("iching forecast failed for {} {}: {e}", req.symbol, tf))?;
        let forecast = forecast_records_from_bars(&forecast_bars).map_err(|e| {
            format!(
                "iching forecast serialization failed for {} {}: {e}",
                req.symbol, tf
            )
        })?;
        let decision_time_ms = last_open_ms;
        let gap_zones =
            extract_recent_gap_zones(&klines, &indicators, decision_time_ms, gaps.max_zones);
        let records = build_chart_rows(&klines, &indicators, &iching);

        let document = FixedChartDocument {
            schema_version: FIXED_DOCUMENT_SCHEMA_VERSION,
            kind: DocumentKind::FixedDocument,
            title: format!("BingX:{} {}", req.symbol, tf),
            subtitle: None,
            sl_percent: risk.map(|r| format!("{:.0}", r.sl_percent * 100.0)),
            tol_percent: risk.map(|r| format!("{:.2}", r.tol_percent * 100.0)),
            dataset: InteractiveDataset {
                key: DatasetKey::new(&req.symbol, tf.as_str()),
                display_symbol: format!("BingX:{}", req.symbol),
                records,
                gap_zones,
                forecast: Some(forecast),
            },
        };
        let html = render_fixed_html(&document).map_err(|e| e.to_string())?;
        let tf_label = tf.as_str().to_owned();
        if let Some(snap) =
            build_snapshot(tf, &klines, &indicators, &iching, &forecast_bars, now_ms)
        {
            snapshots.insert(tf_label.clone(), snap);
        }
        charts.insert(tf_label, html);
    }

    let output = serde_json::json!({
        "symbol": req.symbol,
        "charts": charts,
        "snapshots": snapshots,
    });
    println!("{output}");
    Ok(())
}

fn build_snapshot(
    tf: Timeframe,
    klines: &[Kline],
    indicators: &[IndicatorRow],
    iching: &[IchingBarRow],
    forecast: &[IchingForecastBar],
    now_ms: i64,
) -> Option<TimeframeSnapshot> {
    if klines.is_empty() || indicators.len() != klines.len() || iching.len() != klines.len() {
        return None;
    }
    let duration_ms = tf.duration_ms();
    let idx = klines
        .iter()
        .rposition(|k| k.time.saturating_add(duration_ms) <= now_ms)
        .unwrap_or(klines.len() - 1);
    let bar = &klines[idx];
    let row = &indicators[idx];
    let ich_row = &iching[idx];
    let open_utc = DateTime::<Utc>::from_timestamp_millis(bar.time)
        .map(|dt| dt.to_rfc3339_opts(SecondsFormat::Secs, true))?;
    let next_shift = find_next_cycle_shift(ich_row.terminal_cast.original.hexagram(), forecast)
        .ok()
        .flatten();
    let iching_summary = format_cycle_summary(ich_row.terminal_cast, next_shift.as_ref()).ok();
    Some(TimeframeSnapshot {
        timeframe: tf.as_str().to_owned(),
        open_utc,
        bars: idx + 1,
        close: bar.close,
        ema200: finite_opt(row.ema200),
        atr_percent: finite_opt(row.atr_percent),
        rssi: finite_opt(row.rssi),
        structure_power: finite_opt(row.structure_power),
        iching_summary,
    })
}

fn finite_opt(val: Option<f64>) -> Option<f64> {
    val.filter(|v| v.is_finite())
}

fn parse_and_validate_request(
    raw: &str,
) -> Result<(RenderChartRequest, Option<RiskProfile>), String> {
    let mut req: RenderChartRequest = serde_json::from_str(raw.trim())
        .map_err(|e| format!("invalid render-chart JSON request: {e}"))?;
    req.symbol = req.symbol.trim().to_owned();
    if req.symbol.is_empty() {
        return Err("symbol must not be empty".into());
    }
    if req.timeframes.is_empty() {
        return Err("timeframes must not be empty".into());
    }
    if !(1..=MAX_LIMIT).contains(&req.limit) {
        return Err(format!("limit must be 1..={MAX_LIMIT}"));
    }
    let risk = match (req.sl_percent, req.tol_percent) {
        (Some(sl), Some(tol)) => Some(RiskProfile::new(sl, tol).map_err(|e| e.to_string())?),
        (None, None) => None,
        _ => return Err("sl_percent and tol_percent must be supplied together".into()),
    };
    Ok((req, risk))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minimal_and_full_json_requests() {
        let (min_req, min_risk) = parse_and_validate_request(r#"{"symbol":" BTC-USDT "}"#).unwrap();
        assert_eq!(min_req.symbol, "BTC-USDT");
        assert_eq!(min_req.timeframes, vec![Timeframe::H4]);
        assert_eq!(min_req.limit, MAX_LIMIT);
        assert!(min_risk.is_none());

        let (full_req, full_risk) = parse_and_validate_request(
            r#"{"symbol":"ETH-USDT","timeframes":["4h","1d"],"sl_percent":0.02,"tol_percent":0.01,"limit":500}"#,
        )
        .unwrap();
        assert_eq!(full_req.timeframes, vec![Timeframe::H4, Timeframe::D1]);
        assert_eq!(full_req.limit, 500);
        assert!(full_risk.is_some());
    }

    #[test]
    fn rejects_invalid_render_chart_requests() {
        let cases = [
            r#"{"symbol":"BTC-USDT","extra":1}"#,
            r#"{"symbol":"   "}"#,
            r#"{"symbol":"BTC-USDT","timeframes":[]}"#,
            r#"{"symbol":"BTC-USDT","timeframes":["4H"]}"#,
            r#"{"symbol":"BTC-USDT","limit":0}"#,
            r#"{"symbol":"BTC-USDT","sl_percent":0.02}"#,
        ];
        for raw in cases {
            assert!(
                parse_and_validate_request(raw).is_err(),
                "expected error for {raw}"
            );
        }
    }

    #[test]
    fn builds_snapshot_using_latest_closed_bar_and_finite_fields() {
        let base = 1_704_067_200_000_i64; // 2024-01-01T00:00:00Z
        let step = Timeframe::H4.duration_ms();
        let klines = vec![
            Kline {
                open: 100.0,
                high: 102.0,
                low: 99.0,
                close: 101.5,
                volume: 500.0,
                time: base,
                adjclose: None,
            },
            Kline {
                open: 101.5,
                high: 103.0,
                low: 101.0,
                close: 999.0,
                volume: 50.0,
                time: base + step,
                adjclose: None,
            },
        ];
        let indicators = vec![
            IndicatorRow {
                ema200: Some(98.0),
                atr_percent: Some(0.032),
                rssi: Some(54.2),
                structure_power: Some(12.5),
                ..IndicatorRow::default()
            },
            IndicatorRow {
                ema200: Some(f64::NAN),
                ..IndicatorRow::default()
            },
        ];
        let iching = compute_iching_trajectory(&klines, Timeframe::H4).unwrap();
        let forecast = compute_iching_forecast(klines[0].time, Timeframe::H4, None).unwrap();
        // Second bar closes at base + 2*step; evaluate 1ms before that close so bar 0 is latest closed.
        let now_ms = base + 2 * step - 1;
        let snap = build_snapshot(
            Timeframe::H4,
            &klines,
            &indicators,
            &iching,
            &forecast,
            now_ms,
        )
        .unwrap();
        assert_eq!(snap.timeframe, "4h");
        assert_eq!(snap.open_utc, "2024-01-01T00:00:00Z");
        assert_eq!(snap.bars, 1);
        assert_eq!(snap.close, 101.5);
        assert_eq!(snap.ema200, Some(98.0));
        assert_eq!(snap.atr_percent, Some(0.032));
        assert_eq!(snap.rssi, Some(54.2));
        assert_eq!(snap.structure_power, Some(12.5));
        assert!(
            snap.iching_summary
                .as_deref()
                .is_some_and(|s| !s.is_empty())
        );
    }
}
