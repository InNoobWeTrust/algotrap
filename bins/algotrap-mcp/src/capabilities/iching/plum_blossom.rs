//! One native Plum Blossom tool for instant casts, candle-aligned trajectories, and calendar forecasts.

#[path = "candles.rs"]
mod candles;
#[path = "forecast.rs"]
mod forecast;

use crate::{
    capabilities::market::{
        focus::CandleFocus,
        selection::{MAX_LAST_ROWS, MAX_SKIP_ROWS, ParentRef},
        series::read_series,
    },
    mcp::server::DataServer,
};
use algotrap_core::CoreError;
use algotrap_core::exchange::bingx::MAX_LIMIT;
use algotrap_core::model::Timeframe;
use algotrap_core::ta::iching::{
    self, EnrichedIchingReading, IchingSignal, LeapMonthPolicy, TIME_POLICY_ID, enrich_signal,
};
use chrono::{DateTime, Utc};
use forecast::{MAX_HORIZON_BARS, PlumBlossomForecastArguments, read_forecast};
use rmcp::{
    ErrorData, RoleServer,
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock},
    service::RequestContext,
};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use serde_json::{Map, json};
use std::borrow::Cow;

#[rmcp::tool_router(router = iching_router, vis = "pub(crate)")]
impl DataServer {
    #[rmcp::tool(
        description = "Cast Plum Blossom I-Ching (Meihua Yishu) with full classical meaning and Ti/Yong Five-Element dynamics. \
            Choose exactly one flat input mode: \
            (1) {datetime, leap_month_policy} for an instant RFC3339 reading; \
            (2) {symbol, timeframes?, limit?, last_rows?, skip_rows?, include_forming?, parent?, forecast_bars?} for candle-aligned trajectories (plus optional forward bars); \
            (3) {timeframe, horizon_bars?, from_datetime?, leap_month_policy?} for pure calendar future horizon & cycle transitions without a symbol. \
            Hexagrams use bottom-line MSB six-bit identity Q (0–63: Q = 32*l1 + 16*l2 + 8*l3 + 4*l4 + 2*l5 + l6; Yang=1, Yin=0; energy = Q - 31.5 so positive = nascent Yang rising from bottom, negative = Yin dominance). \
            Each reading includes King Wen number, glyph, Chinese/English name, upper/lower trigrams, archetype, moving line (1=bottom..6=top), and Ti/Yong Wu Xing arc across Original (current macro climate), Mutual (hidden internal buildup), and Transformed (emerging tendency), plus future transitions to help extrapolate macro-cycle crowd psychology."
    )]
    async fn iching_plum_blossom(
        &self,
        Parameters(arguments): Parameters<PlumBlossomInput>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        match arguments {
            PlumBlossomInput::Instant(arguments) => read_instant(arguments, ctx).await,
            PlumBlossomInput::Candles(arguments) => {
                let forecast_bars = arguments.forecast_bars;
                if let Some(count) = forecast_bars
                    && !(1..=MAX_HORIZON_BARS).contains(&count)
                {
                    return Err(ErrorData::invalid_params(
                        format!("forecast_bars must be between 1 and {MAX_HORIZON_BARS}"),
                        None,
                    ));
                }
                let focus = arguments
                    .into_candle_focus()
                    .resolve(&self.profiles)
                    .map_err(|reason| ErrorData::invalid_params(reason, None))?;
                read_series(
                    &self.candles,
                    focus,
                    json!({
                        "time_policy": TIME_POLICY_ID,
                        "leap_month_policy": LeapMonthPolicy::Allow,
                    }),
                    ctx,
                    move |batch, selected| {
                        candles::project_with_forecast(batch, selected, forecast_bars)
                    },
                )
                .await
            }
            PlumBlossomInput::Forecast(arguments) => read_forecast(arguments, ctx).await,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(
    untagged,
    expecting = "one flat Plum Blossom input: {datetime, leap_month_policy}, {symbol, ...}, or {timeframe, ...}"
)]
enum PlumBlossomInput {
    Instant(PlumBlossomArguments),
    Candles(IchingCandlesArguments),
    Forecast(PlumBlossomForecastArguments),
}

// Advertise all flat fields at object root while routing validation by required discriminant.
impl JsonSchema for PlumBlossomInput {
    fn schema_name() -> Cow<'static, str> {
        "PlumBlossomInput".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let instant = PlumBlossomArguments::json_schema(generator);
        let candles = IchingCandlesArguments::json_schema(generator);
        let forecast = PlumBlossomForecastArguments::json_schema(generator);
        let mut properties = Map::new();
        for mode in [&instant, &candles, &forecast] {
            let fields = mode.as_value()["properties"]
                .as_object()
                .expect("named object input");
            // Pi drops null on optional non-nullable root properties before checking the chosen mode.
            properties.extend(
                fields.iter().map(|(name, field)| {
                    (name.clone(), json!({"anyOf": [field, {"type": "null"}]}))
                }),
            );
        }
        json_schema!({
            "type": "object",
            "additionalProperties": false,
            "properties": properties,
            "if": {"required": ["symbol"]},
            "then": candles,
            "else": {
                "if": {"required": ["timeframe"]},
                "then": forecast,
                "else": instant,
            },
        })
    }
}

/// Explicit RFC3339 instant and domain leap policy; no implicit clock or defaults.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct PlumBlossomArguments {
    /// RFC3339 datetime with an explicit UTC offset.
    datetime: String,
    /// Required even though the domain enum itself implements Default.
    leap_month_policy: LeapMonthPolicy,
}

/// Candle-backed Plum Blossom mode with optional forward horizon bars.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct IchingCandlesArguments {
    /// Required BingX ticker symbol, such as BTC-USDT.
    #[schemars(length(min = 1), regex(pattern = r"\S"))]
    symbol: String,
    /// Choose intervals in caller order. Omitted requests only the first configured interval, or 4h.
    #[schemars(length(min = 1, max = 4), extend("uniqueItems" = true))]
    timeframes: Option<Vec<Timeframe>>,
    /// Number of candles requested from BingX per interval, before row selection.
    #[serde(default = "default_limit")]
    #[schemars(range(min = 1, max = MAX_LIMIT))]
    limit: u32,
    /// Return up to this many rows per interval, ending before the skipped rows.
    #[serde(default = "default_last_rows")]
    #[schemars(range(min = 1, max = MAX_LAST_ROWS))]
    last_rows: usize,
    /// Omit this many newest eligible rows; selection remains anchored to the snapshot.
    #[serde(default)]
    #[schemars(range(min = 0, max = MAX_SKIP_ROWS))]
    skip_rows: usize,
    /// Include a still-forming candle when it is within the snapshot time.
    #[serde(default)]
    include_forming: bool,
    /// Optional parent interval/open reference for selecting fully contained child slots.
    #[serde(
        default,
        deserialize_with = "ParentRef::when_present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "ParentRef")]
    parent: Option<ParentRef>,
    /// Optional number of future bars (`1..=60`) to project after the latest displayed bar.
    #[schemars(range(min = 1, max = 60))]
    forecast_bars: Option<usize>,
}

impl IchingCandlesArguments {
    fn into_candle_focus(self) -> CandleFocus {
        CandleFocus::from_parts(
            self.symbol,
            self.timeframes,
            self.limit,
            self.last_rows,
            self.skip_rows,
            self.include_forming,
            self.parent,
        )
    }
}

fn default_limit() -> u32 {
    MAX_LIMIT
}

fn default_last_rows() -> usize {
    1
}

async fn read_instant(
    arguments: PlumBlossomArguments,
    ctx: RequestContext<RoleServer>,
) -> Result<CallToolResult, ErrorData> {
    cancellation_boundary(&ctx).await?;
    let datetime = match parse_datetime(&arguments.datetime) {
        Ok(datetime) => datetime,
        Err(error) => return Ok(tool_error(error)),
    };
    cancellation_boundary(&ctx).await?;
    let signal = iching::plum_blossom_signal_with_policy(datetime, arguments.leap_month_policy);
    cancellation_boundary(&ctx).await?;
    let signal = match signal {
        Ok(signal) => signal,
        Err(error) => return Ok(tool_error(error)),
    };
    let reading = match enrich_signal(signal) {
        Ok(reading) => reading,
        Err(error) => return Ok(tool_error(error)),
    };
    let json = serde_json::to_string(&PlumBlossomOutput {
        datetime,
        time_policy: TIME_POLICY_ID,
        leap_month_policy: arguments.leap_month_policy,
        signal,
        reading,
    });
    cancellation_boundary(&ctx).await?;
    let json = json.map_err(|error| {
        ErrorData::internal_error(
            format!("Plum Blossom result serialization failed: {error}"),
            None,
        )
    })?;
    Ok(CallToolResult::success(vec![ContentBlock::text(json)]))
}

/// Transport provenance + raw numeric channel + classical Plum Blossom reading.
#[derive(Serialize)]
struct PlumBlossomOutput {
    datetime: DateTime<Utc>,
    time_policy: &'static str,
    leap_month_policy: LeapMonthPolicy,
    signal: IchingSignal,
    reading: EnrichedIchingReading,
}

pub(super) async fn cancellation_boundary(
    ctx: &RequestContext<RoleServer>,
) -> Result<(), ErrorData> {
    tokio::task::yield_now().await;
    ctx.ct
        .run_until_cancelled(std::future::ready(()))
        .await
        .ok_or_else(|| ErrorData::internal_error("request cancelled", None))
}

pub(super) fn parse_datetime(datetime: &str) -> algotrap_core::CoreResult<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(datetime)
        .map(|instant| instant.with_timezone(&Utc))
        .map_err(|error| {
            CoreError::Validation(format!(
                "datetime must be an RFC3339 instant with an explicit offset ({error})"
            ))
        })
}

pub(super) fn tool_error(error: CoreError) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(format!("{error:?}"))])
}

#[cfg(test)]
mod tests {
    use super::*;
    use algotrap_core::ta::iching::HexagramEnergy;
    use serde_json::json;

    #[test]
    fn arguments_dispatch_all_three_flat_modes_and_reject_mixed_or_unknowns() {
        for invalid in [
            json!({}),
            json!({"datetime": "2024-02-10T00:00:00Z"}),
            json!({"leap_month_policy": "Reject"}),
            json!({"datetime": "2024-02-10T00:00:00Z", "leap_month_policy": null}),
            json!({"datetime": "2024-02-10T00:00:00Z", "leap_month_policy": "reject"}),
            json!({"datetime": 0, "leap_month_policy": "Allow"}),
            json!({"datetime": "2024-02-10T00:00:00Z", "leap_month_policy": "Allow", "now": true}),
            json!({"symbol": "BTC-USDT", "datetime": "2024-02-10T00:00:00Z"}),
            json!({"symbol": "BTC-USDT", "timeframe": "4h"}),
            json!({"timeframe": "4h", "datetime": "2024-02-10T00:00:00Z"}),
        ] {
            assert!(
                serde_json::from_value::<PlumBlossomInput>(invalid.clone()).is_err(),
                "expected error for {invalid}"
            );
        }

        for policy in ["Reject", "Allow"] {
            let input: PlumBlossomInput = serde_json::from_value(json!({
                "datetime": "2024-02-10T08:00:00+08:00", "leap_month_policy": policy
            }))
            .unwrap();
            let PlumBlossomInput::Instant(arguments) = input else {
                panic!("expected an instant cast");
            };
            assert_eq!(
                serde_json::to_value(arguments.leap_month_policy).unwrap(),
                policy
            );
        }

        let candles: PlumBlossomInput = serde_json::from_value(json!({
            "symbol": "BTC-USDT",
            "timeframes": ["4h"],
            "forecast_bars": 8
        }))
        .unwrap();
        let PlumBlossomInput::Candles(c) = candles else {
            panic!("expected candles mode");
        };
        assert_eq!(c.symbol, "BTC-USDT");
        assert_eq!(c.forecast_bars, Some(8));

        let forecast: PlumBlossomInput = serde_json::from_value(json!({
            "timeframe": "4h",
            "horizon_bars": 6,
            "from_datetime": "2026-12-06T12:00:00Z"
        }))
        .unwrap();
        let PlumBlossomInput::Forecast(f) = forecast else {
            panic!("expected forecast mode");
        };
        assert_eq!(f.timeframe, Timeframe::H4);
        assert_eq!(f.horizon_bars, Some(6));
    }

    #[test]
    fn generated_schema_covers_all_three_modes_and_disallows_extra_fields() {
        let schema = serde_json::to_value(schemars::schema_for!(PlumBlossomInput)).unwrap();
        let props = schema["properties"].as_object().unwrap();
        assert!(props.contains_key("datetime"));
        assert!(props.contains_key("symbol"));
        assert!(props.contains_key("timeframe"));
        assert!(props.contains_key("forecast_bars"));
        assert!(props.contains_key("horizon_bars"));
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(schema["if"]["required"], json!(["symbol"]));
        assert_eq!(schema["else"]["if"]["required"], json!(["timeframe"]));
    }

    #[test]
    fn native_offset_parsing_normalizes_the_instant_without_losing_fractions() {
        let utc = parse_datetime("2024-02-10T00:00:00.123456789Z").unwrap();
        for explicit in [
            "2024-02-10T08:00:00.123456789+08:00",
            "2024-02-09T19:00:00.123456789-05:00",
        ] {
            assert_eq!(parse_datetime(explicit).unwrap(), utc);
        }
        assert_eq!(
            serde_json::to_value(utc).unwrap(),
            "2024-02-10T00:00:00.123456789Z"
        );
    }

    #[test]
    fn semantic_parse_failures_are_actionable_domain_validation_errors() {
        for invalid in [
            "",
            "now",
            "2024-02-10",
            "2024-02-10T00:00:00",
            "2024-02-30T00:00:00Z",
        ] {
            let error = parse_datetime(invalid).unwrap_err();
            assert!(matches!(error, CoreError::Validation(_)));
            let msg = error.to_string();
            assert!(msg.contains("RFC3339"));
            assert!(msg.contains("explicit offset"));
        }
    }

    #[test]
    fn complete_payload_preserves_signal_and_enriched_classical_reading() {
        let datetime = parse_datetime("2024-02-10T08:00:00+08:00").unwrap();
        let signal =
            iching::plum_blossom_signal_with_policy(datetime, LeapMonthPolicy::Reject).unwrap();
        let reading = enrich_signal(signal).unwrap();
        let payload = PlumBlossomOutput {
            datetime,
            time_policy: TIME_POLICY_ID,
            leap_month_policy: LeapMonthPolicy::Reject,
            signal,
            reading,
        };
        let encoded = serde_json::to_string(&payload).unwrap();
        let decoded: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.as_object().unwrap().len(), 5);
        assert_eq!(decoded["datetime"], "2024-02-10T00:00:00Z");
        assert_eq!(decoded["time_policy"], TIME_POLICY_ID);
        assert_eq!(decoded["leap_month_policy"], "Reject");
        assert_eq!(decoded["signal"], serde_json::to_value(signal).unwrap());
        assert!(decoded["reading"]["original"]["king_wen"].is_number());
        assert!(decoded["reading"]["ti_yong"]["phase_arc"].is_string());
    }

    #[test]
    fn native_signal_optionals_stay_null_not_omitted_or_recomputed() {
        let channel = HexagramEnergy::new(10).unwrap();
        let signal = IchingSignal {
            original: channel,
            transformed: None,
            mutual: channel,
            moving_line: None,
        };
        let payload = PlumBlossomOutput {
            datetime: parse_datetime("2024-02-10T00:00:00Z").unwrap(),
            time_policy: TIME_POLICY_ID,
            leap_month_policy: LeapMonthPolicy::Allow,
            signal,
            reading: enrich_signal(signal).unwrap(),
        };
        let value = serde_json::to_value(payload).unwrap();
        assert_eq!(value["signal"].as_object().unwrap().len(), 4);
        assert_eq!(
            value["signal"]["original"],
            json!({"hexagram": 10, "energy": -21.5})
        );
        assert_eq!(value["signal"]["mutual"], value["signal"]["original"]);
        assert_eq!(value["signal"]["transformed"], serde_json::Value::Null);
        assert_eq!(value["signal"]["moving_line"], serde_json::Value::Null);
        assert_eq!(value["reading"]["transformed"], serde_json::Value::Null);
        assert_eq!(value["reading"]["ti_yong"], serde_json::Value::Null);
    }

    #[test]
    fn calendar_forecast_payload_produces_horizon_and_cycle_transitions() {
        let anchor_ms = parse_datetime("2024-02-10T00:00:00Z")
            .unwrap()
            .timestamp_millis();
        let (bars, transitions) =
            forecast::build_forecast_payload(anchor_ms, Timeframe::H4, 10).unwrap();
        assert_eq!(bars.len(), 10);
        assert!(!transitions.is_empty());
        assert!(bars[0]["reading"]["original"]["name"].is_string());
        assert!(transitions[0]["from_hexagram"].is_string());
        assert!(transitions[0]["to_hexagram"].is_string());
    }

    #[test]
    fn native_tool_error_keeps_whole_domain_diagnostics_separate_from_success() {
        let error = CoreError::Validation("unsupported calendar date".into());
        let expected = format!("{error:?}");
        let result = tool_error(error);
        assert_eq!(result.is_error, Some(true));
        assert!(result.structured_content.is_none());
        assert_eq!(result.content.len(), 1);
        let content = serde_json::to_value(&result.content[0]).unwrap();
        assert_eq!(content["type"], "text");
        assert_eq!(content["text"], expected);
        assert!(expected.contains("Validation"));
        assert!(expected.contains("unsupported calendar date"));
    }
}
