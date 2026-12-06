//! Grouped indicator and gap-zone MCP tool implementations backed by `algotrap-core`.

use std::collections::HashSet;

use algotrap_core::indicators::{
    GapZoneConfig, IndicatorName, IndicatorPeriods, RiskProfile, compute_indicators,
    extract_recent_gap_zones,
};
use rmcp::{ErrorData, RoleServer, model::CallToolResult, service::RequestContext};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{
    capabilities::market::{
        candles::CandleBatch,
        profiles::TickerProfiles,
        series::{CandleFocus, read_series},
    },
    mcp::server::DataServer,
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IndicatorsArguments {
    #[serde(flatten)]
    focus: CandleFocus,
    /// Optional subset of indicators to compute and return. Defaults to core set: ema200, atr, atr_percent, rssi, structure_power, volume_sma.
    #[serde(default)]
    indicators: Option<Vec<IndicatorName>>,
    /// Optional lookback overrides for this call only.
    #[serde(default)]
    periods: Option<IndicatorPeriods>,
    /// Optional ATR band multiplier in [0.5, 5.0] (used by atr_upperband, atr_lowerband, band_reversion, atr_reversion_percent).
    #[serde(default)]
    #[schemars(range(min = 0.5, max = 5.0))]
    atr_band_multiplier: Option<f64>,
    /// Optional ATR gap multiplier in [0.5, 5.0] (used by is_atr_gap).
    #[serde(default)]
    #[schemars(range(min = 0.5, max = 5.0))]
    atr_gap_multiplier: Option<f64>,
    /// Stop-loss fraction in [0, 1] for leverage (paired with tol_percent unless ticker profile exists).
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1.0))]
    sl_percent: Option<f64>,
    /// Tolerance fraction in [0, 1] for leverage (paired with sl_percent unless ticker profile exists).
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1.0))]
    tol_percent: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GapZonesArguments {
    #[serde(flatten)]
    focus: CandleFocus,
    /// Optional ATR lookback override (5..=200, default 42).
    #[serde(default)]
    #[schemars(range(min = 5, max = 200))]
    atr_period: Option<usize>,
    /// Optional gap-zone thresholds and max_zones budget.
    #[serde(default)]
    gap_zones: Option<GapZoneConfig>,
}

pub(crate) async fn read_indicators(
    server: &DataServer,
    args: IndicatorsArguments,
    ctx: RequestContext<RoleServer>,
) -> Result<CallToolResult, ErrorData> {
    let focus = args
        .focus
        .resolve(&server.profiles)
        .map_err(|why| ErrorData::invalid_params(why, None))?;
    let selected = dedupe_indicators(args.indicators);
    if selected.is_empty() {
        return Err(ErrorData::invalid_params(
            "indicators must not be an empty list",
            None,
        ));
    }

    let periods = args.periods.unwrap_or_default();
    periods
        .validate()
        .map_err(|e| ErrorData::invalid_params(e.to_string(), None))?;

    let mut gaps = GapZoneConfig::default();
    if let Some(m) = args.atr_band_multiplier {
        gaps.atr_band_multiplier = m;
    }
    if let Some(m) = args.atr_gap_multiplier {
        gaps.atr_gap_multiplier = m;
    }
    gaps.validate()
        .map_err(|e| ErrorData::invalid_params(e.to_string(), None))?;

    let risk = resolve_risk(
        args.sl_percent,
        args.tol_percent,
        &server.profiles,
        &focus.symbol,
    )
    .map_err(|why| ErrorData::invalid_params(why, None))?;

    let extra = json!({
        "indicators": selected,
        "periods": periods,
    });
    read_series(&server.candles, focus, extra, ctx, move |batch, window| {
        project_indicators(batch, window, &selected, &periods, &gaps, risk)
    })
    .await
}

fn project_indicators(
    batch: &CandleBatch,
    window: &crate::capabilities::market::selection::SelectedWindow,
    selected: &[IndicatorName],
    periods: &IndicatorPeriods,
    gaps: &GapZoneConfig,
    risk: Option<RiskProfile>,
) -> Result<Value, String> {
    let computed = compute_indicators(&batch.bars, Some(selected), periods, gaps, risk, false)
        .map_err(|e| format!("Indicator calculation failed: {e}"))?;
    let rows = window
        .rows
        .iter()
        .map(|sel| {
            let bar = batch
                .bars
                .get(sel.source_index)
                .ok_or("Missing bar index")?;
            let ind = computed
                .get(sel.source_index)
                .ok_or("Missing indicator row")?;
            let mut obj = match serde_json::to_value(&sel.stamp) {
                Ok(Value::Object(m)) => m,
                _ => return Err("Invalid row stamp".into()),
            };
            obj.insert("close".into(), json!(bar.close));
            ind.write_subset_to(selected, &mut obj);
            Ok(Value::Object(obj))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(json!({ "rows": rows }))
}

pub(crate) async fn read_gap_zones(
    server: &DataServer,
    args: GapZonesArguments,
    ctx: RequestContext<RoleServer>,
) -> Result<CallToolResult, ErrorData> {
    let focus = args
        .focus
        .resolve(&server.profiles)
        .map_err(|why| ErrorData::invalid_params(why, None))?;
    let mut periods = IndicatorPeriods::default();
    if let Some(p) = args.atr_period {
        periods.atr = p;
    }
    periods
        .validate()
        .map_err(|e| ErrorData::invalid_params(e.to_string(), None))?;

    let gaps = args.gap_zones.unwrap_or_default();
    gaps.validate()
        .map_err(|e| ErrorData::invalid_params(e.to_string(), None))?;

    let extra = json!({
        "atr_period": periods.atr,
        "gap_zones": gaps,
    });
    read_series(&server.candles, focus, extra, ctx, move |batch, window| {
        project_gap_zones(batch, window, &periods, &gaps)
    })
    .await
}

fn project_gap_zones(
    batch: &CandleBatch,
    window: &crate::capabilities::market::selection::SelectedWindow,
    periods: &IndicatorPeriods,
    gaps: &GapZoneConfig,
) -> Result<Value, String> {
    let computed = compute_indicators(
        &batch.bars,
        Some(&[IndicatorName::IsAtrGap, IndicatorName::BodyRatio]),
        periods,
        gaps,
        None,
        true,
    )
    .map_err(|e| format!("Gap-zone calculation failed: {e}"))?;

    let mut out = Map::new();
    if let Some(last) = window.rows.last() {
        let decision_time_ms = batch.bars[last.source_index].time;
        let zones =
            extract_recent_gap_zones(&batch.bars, &computed, decision_time_ms, gaps.max_zones);
        out.insert("zones_as_of_utc".into(), json!(last.stamp.open_utc));
        out.insert("recent_gap_zones".into(), json!(zones));
    } else {
        out.insert("recent_gap_zones".into(), json!([]));
        out.insert(
            "zones_unavailable_reason".into(),
            json!("No displayed row is available for a zone cutoff."),
        );
    }
    Ok(Value::Object(out))
}

fn dedupe_indicators(requested: Option<Vec<IndicatorName>>) -> Vec<IndicatorName> {
    let Some(list) = requested else {
        return IndicatorName::CORE_DEFAULT.to_vec();
    };
    let mut seen = HashSet::new();
    list.into_iter().filter(|name| seen.insert(*name)).collect()
}

fn resolve_risk(
    sl_percent: Option<f64>,
    tol_percent: Option<f64>,
    profiles: &TickerProfiles,
    symbol: &str,
) -> Result<Option<RiskProfile>, String> {
    let defaults = profiles.find(symbol).map(|(_, risk)| risk);
    let sl = sl_percent.or(defaults.map(|(s, _)| s));
    let tol = tol_percent.or(defaults.map(|(_, t)| t));
    match (sl, tol) {
        (None, None) => Ok(None),
        (Some(s), Some(t)) => RiskProfile::new(s, t).map(Some).map_err(|e| e.to_string()),
        _ => Err(
            "sl_percent and tol_percent must both be supplied for a ticker without a profile"
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capabilities::market::selection::{ReadWindow, SelectedWindow, select_window};
    use algotrap_core::model::{Kline, Timeframe};

    fn sample_batch(count: usize, step_ms: i64) -> CandleBatch {
        let base = 1_704_067_200_000_i64;
        let bars = (0..count)
            .map(|i| {
                let is_gap = i == 4;
                let open = 100.0 + (i as f64) * 0.2;
                let high = if is_gap { open + 25.0 } else { open + 1.5 };
                let low = open - 0.5;
                let close = if is_gap { open + 24.0 } else { open + 0.8 };
                Kline {
                    time: base + (i as i64) * step_ms,
                    open,
                    high,
                    low,
                    close,
                    volume: 1_000.0,
                    adjclose: None,
                }
            })
            .collect();
        CandleBatch {
            bars,
            fetched_at_ms: base + (count as i64 + 1) * step_ms,
        }
    }

    #[test]
    fn schema_exposes_optional_indicators_subset_parameter() {
        let schema = schemars::schema_for!(IndicatorsArguments).to_value();
        let props = schema["properties"].as_object().unwrap();
        assert!(props.contains_key("indicators"));
        assert!(props.contains_key("symbol"));
        assert!(!props.contains_key("include_zones"));
    }

    #[test]
    fn dedupes_indicators_and_defaults_to_core_six() {
        assert_eq!(dedupe_indicators(None), IndicatorName::CORE_DEFAULT);
        let deduped = dedupe_indicators(Some(vec![
            IndicatorName::Ema200,
            IndicatorName::Atr,
            IndicatorName::Ema200,
        ]));
        assert_eq!(deduped, vec![IndicatorName::Ema200, IndicatorName::Atr]);
    }

    #[test]
    fn resolves_risk_from_override_or_profile() {
        let empty = TickerProfiles::default();
        assert!(
            resolve_risk(None, None, &empty, "BTC-USDT")
                .unwrap()
                .is_none()
        );
        assert!(resolve_risk(Some(0.02), None, &empty, "BTC-USDT").is_err());
        let explicit = resolve_risk(Some(0.02), Some(0.01), &empty, "BTC-USDT")
            .unwrap()
            .unwrap();
        assert!((explicit.sl_percent - 0.02).abs() < 1e-12);
    }

    #[test]
    fn projects_selected_indicator_subset_and_prior_gap_zones() {
        let batch = sample_batch(60, Timeframe::H4.duration_ms());
        let rw = ReadWindow::new(2, 0, false, None).unwrap();
        let window = select_window("BTC-USDT", Timeframe::H4, 60, &batch, &rw).unwrap();
        let periods = IndicatorPeriods {
            atr: 5,
            ..IndicatorPeriods::default()
        };
        let gaps = GapZoneConfig::default();

        let val = project_indicators(
            &batch,
            &window,
            &[IndicatorName::Ema200, IndicatorName::Atr],
            &periods,
            &gaps,
            None,
        )
        .unwrap();
        let rows = val["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        let row = rows[1].as_object().unwrap();
        assert!(row.contains_key("open_utc"));
        assert!(row.contains_key("atr"));
        assert!(!row.contains_key("rssi"));

        let zones = project_gap_zones(&batch, &window, &periods, &gaps).unwrap();
        let zone_list = zones["recent_gap_zones"].as_array().unwrap();
        assert!(!zone_list.is_empty());

        let empty_window = SelectedWindow {
            meta: window.meta,
            rows: vec![],
        };
        let empty_zones = project_gap_zones(&batch, &empty_window, &periods, &gaps).unwrap();
        assert!(empty_zones.get("zones_unavailable_reason").is_some());
    }
}
