//! I-Ching domain types and validated constructors.

use crate::{CoreError, CoreResult};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Time-policy identifier for CST+08 fixed-offset casts.
pub const TIME_POLICY_ID: &str = "cst-utc8-fixed-v1";

/// Leap-month handling policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub enum LeapMonthPolicy {
    /// Reject leap months with a validation error.
    #[default]
    #[serde(rename = "Reject")]
    Reject,
    /// Permit leap months; `lunar_month` is used as-is.
    #[serde(rename = "Allow")]
    Allow,
}

/// One plottable I-Ching hexagram-energy channel (`energy == hexagram as f64 - 31.5`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, JsonSchema)]
pub struct HexagramEnergy {
    hexagram: u8,
    energy: f64,
}

impl HexagramEnergy {
    /// Creates a validated hexagram-energy channel (`hexagram` in `0..=63`).
    pub fn new(hexagram: u8) -> CoreResult<Self> {
        if hexagram > 63 {
            return Err(CoreError::Validation("hexagram must be 0..=63".into()));
        }
        Ok(Self {
            hexagram,
            energy: f64::from(hexagram) - 31.5,
        })
    }

    pub const fn hexagram(self) -> u8 {
        self.hexagram
    }

    pub const fn energy(self) -> f64 {
        self.energy
    }
}

/// Complete I-Ching reading at one instant.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, JsonSchema)]
pub struct IchingSignal {
    pub original: HexagramEnergy,
    pub transformed: Option<HexagramEnergy>,
    pub mutual: HexagramEnergy,
    pub moving_line: Option<u8>,
}

/// Three-line Xiantian trigram (`lines[0]` = bottom line).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Trigram {
    lines: [u8; 3],
}

impl Trigram {
    pub fn from_num(n: u8) -> CoreResult<Self> {
        let lines = match n {
            1 => [1, 1, 1],
            2 => [1, 1, 0],
            3 => [1, 0, 1],
            4 => [1, 0, 0],
            5 => [0, 1, 1],
            6 => [0, 1, 0],
            7 => [0, 0, 1],
            8 => [0, 0, 0],
            _ => return Err(CoreError::Validation("trigram number must be 1..=8".into())),
        };
        Ok(Self { lines })
    }

    pub fn from_num_mod8(s: u32) -> CoreResult<Self> {
        let r = s % 8;
        let n = if r == 0 { 8 } else { r as u8 };
        Self::from_num(n)
    }
}

/// Six-line I-Ching hexagram (`lines[0]` = bottom line).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hexagram {
    lines: [u8; 6],
}

impl Hexagram {
    pub fn from_trigrams(upper: Trigram, lower: Trigram) -> Self {
        let u = upper.lines;
        let l = lower.lines;
        Self {
            lines: [l[0], l[1], l[2], u[0], u[1], u[2]],
        }
    }

    pub fn binary_index(self) -> u8 {
        let mut b: u8 = 0;
        for (i, &line) in self.lines.iter().enumerate() {
            if line == 1 {
                b |= 1 << i;
            }
        }
        b
    }

    pub fn flip_line(self, line: u8) -> CoreResult<Self> {
        if !(1..=6).contains(&line) {
            return Err(CoreError::Validation("line must be 1..=6".into()));
        }
        let mut lines = self.lines;
        lines[(line - 1) as usize] ^= 1;
        Ok(Self { lines })
    }

    pub fn mutual(self) -> Self {
        let l = self.lines;
        Self {
            lines: [l[1], l[2], l[3], l[2], l[3], l[4]],
        }
    }
}
