//! One native Plum Blossom tool for an explicit instant or candle-time cast trajectories.

#[path = "candles.rs"]
mod candles;

use crate::{
    capabilities::market::series::{CandleFocus, read_series},
    mcp::server::DataServer,
};
use algotrap_core::CoreError;
use algotrap_core::ta::iching::{self, IchingSignal, LeapMonthPolicy, TIME_POLICY_ID};
use chrono::{DateTime, Utc};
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
        description = "Cast Plum Blossom I-Ching. Choose exactly one flat input: \
            {datetime, leap_month_policy} (RFC3339 with offset, Allow or Reject; no clock default) or \
            {symbol, timeframes?, limit?, last_rows?, skip_rows?, include_forming?, parent?}. \
            limit sets fetch depth, last_rows/skip_rows select rows, include_forming opts in, and \
            parent={timeframe,open_utc} selects whole child slots. Candle casts use bar [open, open + timeframe_duration) and \
            leap-month Allow. opening_cast is at open_utc; terminal_cast is at terminal_cast_utc. Original, \
            transformed and mutual hexagrams are six-bit identities 0–63, not King Wen ordinals. \
            Read a hexagram as six binary digits: the left three are its upper trigram and the right three its lower. The low bit is the bottom line; 1=yang, 0=yin. Moving lines: 1=bottom, 6=top. These are \
            metaphysical readings, not market value or financial signals."
    )]
    async fn iching_plum_blossom(
        &self,
        Parameters(arguments): Parameters<PlumBlossomInput>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        match arguments {
            PlumBlossomInput::Instant(arguments) => read_instant(arguments, ctx).await,
            PlumBlossomInput::Candles(focus) => {
                let focus = focus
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
                    candles::project,
                )
                .await
            }
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(
    untagged,
    expecting = "one flat Plum Blossom input: datetime with explicit leap_month_policy, or symbol with optional window fields"
)]
enum PlumBlossomInput {
    Instant(PlumBlossomArguments),
    Candles(CandleFocus),
}

// Advertise actual fields at the object root: clients that list `properties` should
// not present a zero-argument tool. The same strict native structs define each mode.
impl JsonSchema for PlumBlossomInput {
    fn schema_name() -> Cow<'static, str> {
        "PlumBlossomInput".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let instant = PlumBlossomArguments::json_schema(generator);
        let candles = CandleFocus::json_schema(generator);
        let mut properties = Map::new();
        for mode in [&instant, &candles] {
            let fields = mode.as_value()["properties"]
                .as_object()
                .expect("named object input");
            // Pi drops null on optional non-nullable root properties *before* checking the
            // chosen mode. Preserve the key here so the strict branch can reject mixed inputs.
            properties.extend(
                fields.iter().map(|(name, field)| {
                    (name.clone(), json!({"anyOf": [field, {"type": "null"}]}))
                }),
            );
        }
        json_schema!({
            "type": "object", "additionalProperties": false, "properties": properties,
            "if": {"required": ["symbol"]}, "then": candles, "else": instant,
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
    // The pure domain call is bounded, synchronous and not internally interruptible.
    let signal = iching::plum_blossom_signal_with_policy(datetime, arguments.leap_month_policy);
    cancellation_boundary(&ctx).await?;
    let signal = match signal {
        Ok(signal) => signal,
        Err(error) => return Ok(tool_error(error)),
    };
    let json = serde_json::to_string(&PlumBlossomOutput {
        datetime,
        time_policy: TIME_POLICY_ID,
        leap_month_policy: arguments.leap_month_policy,
        signal,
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

/// Transport provenance only; the domain signal is serialized without remapping.
#[derive(Serialize)]
struct PlumBlossomOutput {
    datetime: DateTime<Utc>,
    time_policy: &'static str,
    leap_month_policy: LeapMonthPolicy,
    signal: IchingSignal,
}

async fn cancellation_boundary(ctx: &RequestContext<RoleServer>) -> Result<(), ErrorData> {
    // Yield is an observation opportunity, not a scheduler-fairness guarantee.
    tokio::task::yield_now().await;
    ctx.ct
        .run_until_cancelled(std::future::ready(()))
        .await
        .ok_or_else(|| ErrorData::internal_error("request cancelled", None))
}

fn parse_datetime(datetime: &str) -> algotrap_core::CoreResult<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(datetime)
        .map(|instant| instant.with_timezone(&Utc))
        .map_err(|error| {
            CoreError::Validation(format!(
                "datetime must be an RFC3339 instant with an explicit offset ({error})"
            ))
        })
}

fn tool_error(error: CoreError) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(format!("{error:?}"))])
}

#[cfg(test)]
mod tests {
    use super::*;
    use algotrap_core::ta::iching::HexagramEnergy;
    use serde_json::json;

    #[test]
    fn arguments_require_explicit_fields_policy_and_reject_unknowns() {
        for invalid in [
            json!({}),
            json!({"datetime": "2024-02-10T00:00:00Z"}),
            json!({"leap_month_policy": "Reject"}),
            json!({"datetime": "2024-02-10T00:00:00Z", "leap_month_policy": null}),
            json!({"datetime": "2024-02-10T00:00:00Z", "leap_month_policy": "reject"}),
            json!({"datetime": 0, "leap_month_policy": "Allow"}),
            json!({"datetime": "2024-02-10T00:00:00Z", "leap_month_policy": "Allow", "now": true}),
        ] {
            assert!(serde_json::from_value::<PlumBlossomInput>(invalid).is_err());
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
    }

    #[test]
    fn generated_schema_requires_both_fields_and_disallows_extra_fields() {
        let schema = serde_json::to_value(schemars::schema_for!(PlumBlossomArguments)).unwrap();
        let required = schema["required"].as_array().unwrap();
        assert_eq!(required.len(), 2);
        assert!(required.contains(&json!("datetime")));
        assert!(required.contains(&json!("leap_month_policy")));
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(schema["properties"]["datetime"]["type"], "string");
        let reference = schema["properties"]["leap_month_policy"]["$ref"]
            .as_str()
            .unwrap()
            .strip_prefix('#')
            .unwrap();
        let policy = schema.pointer(reference).unwrap();
        // Schemars can express the same alternatives as enum values or annotated constants.
        let choices: Vec<_> = match policy["enum"].as_array() {
            Some(values) => values.iter().collect(),
            None => policy["oneOf"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| &v["const"])
                .collect(),
        };
        assert_eq!(choices.len(), 2);
        assert!(choices.contains(&&json!("Reject")));
        assert!(choices.contains(&&json!("Allow")));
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
    fn complete_payload_preserves_the_delegated_signal_and_provenance() {
        let datetime = parse_datetime("2024-02-10T08:00:00+08:00").unwrap();
        let signal =
            iching::plum_blossom_signal_with_policy(datetime, LeapMonthPolicy::Reject).unwrap();
        let payload = PlumBlossomOutput {
            datetime,
            time_policy: TIME_POLICY_ID,
            leap_month_policy: LeapMonthPolicy::Reject,
            signal,
        };
        let encoded = serde_json::to_string(&payload).unwrap();
        let decoded: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.as_object().unwrap().len(), 4);
        assert_eq!(decoded["datetime"], "2024-02-10T00:00:00Z");
        assert_eq!(decoded["time_policy"], TIME_POLICY_ID);
        assert_eq!(decoded["leap_month_policy"], "Reject");
        assert_eq!(decoded["signal"], serde_json::to_value(signal).unwrap());
        assert!(decoded["signal"]["transformed"].is_object());
        assert!(decoded["signal"]["moving_line"].is_number());
    }

    #[test]
    fn native_signal_optionals_stay_null_not_omitted_or_recomputed() {
        let channel = HexagramEnergy::new(10).unwrap();
        let payload = PlumBlossomOutput {
            datetime: parse_datetime("2024-02-10T00:00:00Z").unwrap(),
            time_policy: TIME_POLICY_ID,
            leap_month_policy: LeapMonthPolicy::Allow,
            signal: IchingSignal {
                original: channel,
                transformed: None,
                mutual: channel,
                moving_line: None,
            },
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
