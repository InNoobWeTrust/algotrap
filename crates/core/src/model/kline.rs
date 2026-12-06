use schemars::JsonSchema;
use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

/// Single OHLCV candle with epoch-millisecond timestamp and optional adjusted close.
/// Serialization rejects non-finite floats; provider deserialization accepts string or number.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize, JsonSchema)]
pub struct Kline {
    #[serde(
        deserialize_with = "de_f64_or_string_as_f64",
        serialize_with = "ser_finite_f64"
    )]
    pub open: f64,
    #[serde(
        deserialize_with = "de_f64_or_string_as_f64",
        serialize_with = "ser_finite_f64"
    )]
    pub high: f64,
    #[serde(
        deserialize_with = "de_f64_or_string_as_f64",
        serialize_with = "ser_finite_f64"
    )]
    pub low: f64,
    #[serde(
        deserialize_with = "de_f64_or_string_as_f64",
        serialize_with = "ser_finite_f64"
    )]
    pub close: f64,
    #[serde(
        deserialize_with = "de_f64_or_string_as_f64",
        serialize_with = "ser_finite_f64"
    )]
    pub volume: f64,
    pub time: i64,
    #[serde(
        default,
        deserialize_with = "de_opt_f64_or_string_as_f64",
        serialize_with = "ser_finite_opt_f64"
    )]
    pub adjclose: Option<f64>,
}

impl Kline {
    /// Returns true when OHLCV and optional adjusted close are finite numbers.
    pub fn is_finite(&self) -> bool {
        [self.open, self.high, self.low, self.close, self.volume]
            .into_iter()
            .all(f64::is_finite)
            && self.adjclose.is_none_or(f64::is_finite)
    }
}

fn ser_finite_f64<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    if !value.is_finite() {
        return Err(serde::ser::Error::custom("non-finite Kline float"));
    }
    value.serialize(serializer)
}

fn ser_finite_opt_f64<S: Serializer>(
    value: &Option<f64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    if value.is_some_and(|v| !v.is_finite()) {
        return Err(serde::ser::Error::custom("non-finite Kline adjusted close"));
    }
    value.serialize(serializer)
}

fn de_f64_or_string_as_f64<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::String(s) => s.parse().map_err(de::Error::custom)?,
        Value::Number(num) => num
            .as_f64()
            .ok_or_else(|| de::Error::custom("Invalid number"))?,
        _ => return Err(de::Error::custom("wrong type")),
    })
}

fn de_opt_f64_or_string_as_f64<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<f64>, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::String(s) => Some(s.parse().map_err(de::Error::custom)?),
        Value::Number(num) => Some(
            num.as_f64()
                .ok_or_else(|| de::Error::custom("Invalid number"))?,
        ),
        Value::Null => None,
        _ => return Err(de::Error::custom("wrong type")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rejects_non_finite_serialization_and_parses_string_numbers() {
        let valid: Kline = serde_json::from_value(json!({
            "open": "100.5",
            "high": 102.0,
            "low": "99.0",
            "close": 101.25,
            "volume": "500.0",
            "time": 1_700_000_000_000_i64,
        }))
        .unwrap();
        assert!(valid.is_finite());
        assert_eq!(valid.adjclose, None);
        assert!(serde_json::to_string(&valid).is_ok());

        let invalid = Kline {
            close: f64::NAN,
            ..valid
        };
        assert!(!invalid.is_finite());
        assert!(serde_json::to_string(&invalid).is_err());
    }
}
