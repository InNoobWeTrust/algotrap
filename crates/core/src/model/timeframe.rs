use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fmt::{Display, Formatter, Result as FmtResult};
use std::str::FromStr;

const CANONICAL_TIMEFRAMES: &[&str] = &[
    "1m", "5m", "15m", "30m", "1h", "2h", "4h", "6h", "8h", "12h", "1d", "3d", "1w", "1M",
];

/// Supported market-data intervals and their canonical labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[allow(clippy::upper_case_acronyms)]
pub enum Timeframe {
    M1 = 1,
    M5 = 5,
    M15 = 15,
    M30 = 30,
    H1 = 60,
    H2 = 120,
    H4 = 240,
    H6 = 360,
    H8 = 480,
    H12 = 720,
    D1 = 1_440,
    D3 = 4_320,
    W1 = 10_080,
    MOS1 = 43_200,
}

impl Timeframe {
    /// Canonical labels for all supported timeframes, in enum order.
    pub const ALL_CANONICAL: &'static [&'static str] = CANONICAL_TIMEFRAMES;

    /// Canonical string representation of this timeframe.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::M1 => "1m",
            Self::M5 => "5m",
            Self::M15 => "15m",
            Self::M30 => "30m",
            Self::H1 => "1h",
            Self::H2 => "2h",
            Self::H4 => "4h",
            Self::H6 => "6h",
            Self::H8 => "8h",
            Self::H12 => "12h",
            Self::D1 => "1d",
            Self::D3 => "3d",
            Self::W1 => "1w",
            Self::MOS1 => "1M",
        }
    }

    /// Nominal duration in milliseconds (30 days for `1M`).
    pub const fn duration_ms(self) -> i64 {
        (self as i64) * 60_000
    }

    /// Returns the timeframe's minute-equivalent weight.
    pub const fn weight(self) -> usize {
        self as usize
    }
}

impl Display for Timeframe {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(self.as_str())
    }
}

impl FromStr for Timeframe {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "1m" => Ok(Self::M1),
            "5m" => Ok(Self::M5),
            "15m" => Ok(Self::M15),
            "30m" => Ok(Self::M30),
            "1h" => Ok(Self::H1),
            "2h" => Ok(Self::H2),
            "4h" => Ok(Self::H4),
            "6h" => Ok(Self::H6),
            "8h" => Ok(Self::H8),
            "12h" => Ok(Self::H12),
            "1d" => Ok(Self::D1),
            "3d" => Ok(Self::D3),
            "1w" => Ok(Self::W1),
            "1M" => Ok(Self::MOS1),
            _ => Err(format!("Invalid timeframe: {s}")),
        }
    }
}

impl TryFrom<String> for Timeframe {
    type Error = String;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::from_str(&s)
    }
}

impl From<Timeframe> for String {
    fn from(tf: Timeframe) -> Self {
        tf.as_str().to_owned()
    }
}

impl From<Timeframe> for usize {
    fn from(value: Timeframe) -> Self {
        value as Self
    }
}

impl JsonSchema for Timeframe {
    fn schema_name() -> Cow<'static, str> {
        "Timeframe".into()
    }

    fn inline_schema() -> bool {
        true
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "enum": CANONICAL_TIMEFRAMES,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_roundtrip_and_durations() {
        for label in CANONICAL_TIMEFRAMES {
            let tf: Timeframe = label.parse().unwrap();
            assert_eq!(tf.as_str(), *label);
            assert!(tf.duration_ms() >= 60_000);
        }
        assert_eq!(Timeframe::M5.duration_ms(), 300_000);
        assert_eq!(Timeframe::H4.duration_ms(), 14_400_000);
    }
}
