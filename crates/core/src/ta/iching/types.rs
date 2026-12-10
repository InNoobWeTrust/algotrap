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
pub struct Trigram {
    lines: [u8; 3],
}

impl Trigram {
    /// Creates a Xiantian trigram from its classic number `1..=8`.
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

    /// Returns the raw bottom-first lines (`lines[0]` = bottom).
    pub const fn lines(self) -> [u8; 3] {
        self.lines
    }

    /// Returns the Xiantian trigram number (`1..=8`).
    pub const fn num(self) -> u8 {
        let bits = (self.lines[0] << 2) | (self.lines[1] << 1) | self.lines[2];
        8 - bits
    }
}

/// Six-line I-Ching hexagram (`lines[0]` = bottom line).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hexagram {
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

    /// Bottom-line MSB six-bit identity `Q = Σ lines[i] * 2^(5-i)` (`0..=63`).
    pub fn binary_index(self) -> u8 {
        let mut q: u8 = 0;
        for (i, &line) in self.lines.iter().enumerate() {
            if line == 1 {
                q |= 1 << (5 - i);
            }
        }
        q
    }

    /// Decodes a six-bit bottom-line MSB `Q` (`0..=63`) into its physical lines.
    pub fn from_binary_index(q: u8) -> CoreResult<Self> {
        if q > 63 {
            return Err(CoreError::Validation("hexagram Q must be 0..=63".into()));
        }
        let lines = std::array::from_fn(|i| (q >> (5 - i)) & 1);
        Ok(Self { lines })
    }

    /// Returns the raw bottom-first physical lines (`lines[0]` = bottom).
    pub const fn lines(self) -> [u8; 6] {
        self.lines
    }

    /// Top-to-bottom six-character bit string (`lines[5]` down to `lines[0]`).
    pub fn bits_top_to_bottom(self) -> String {
        self.lines
            .iter()
            .rev()
            .map(|&line| if line == 1 { '1' } else { '0' })
            .collect()
    }

    /// Xiantian trigram number (`1..=8`) of the upper trigram (lines 4–6).
    pub fn upper_trigram_num(self) -> u8 {
        8 - (self.binary_index() & 0b111)
    }

    /// Xiantian trigram number (`1..=8`) of the lower trigram (lines 1–3).
    pub fn lower_trigram_num(self) -> u8 {
        8 - ((self.binary_index() >> 3) & 0b111)
    }

    /// Number of Yang lines (`0..=6`).
    pub fn yang_count(self) -> u8 {
        self.binary_index().count_ones() as u8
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

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_q(lines: [u8; 6]) -> u8 {
        lines
            .iter()
            .enumerate()
            .fold(0u8, |acc, (i, &bit)| acc | (bit << (5 - i)))
    }

    #[test]
    fn exhaustive_64_q_encode_decode_roundtrip() {
        for pattern in 0..64u8 {
            let lines = std::array::from_fn(|i| (pattern >> i) & 1);
            let hexagram = Hexagram { lines };
            let q = reference_q(lines);
            assert_eq!(hexagram.binary_index(), q);
            assert_eq!(Hexagram::from_binary_index(q).unwrap(), hexagram);
            assert_eq!(
                hexagram.bits_top_to_bottom(),
                lines
                    .iter()
                    .rev()
                    .map(|b| char::from(b'0' + b))
                    .collect::<String>()
            );
            assert_eq!(hexagram.yang_count(), pattern.count_ones() as u8);
        }
        assert!(Hexagram::from_binary_index(64).is_err());
    }

    #[test]
    fn all_384_physical_flips_match_q_weights() {
        for pattern in 0..64u8 {
            let lines = std::array::from_fn(|i| (pattern >> i) & 1);
            let hexagram = Hexagram { lines };
            for k in 1..=6u8 {
                let mut expected = lines;
                expected[usize::from(k - 1)] ^= 1;
                let flipped = hexagram.flip_line(k).unwrap();
                assert_eq!(flipped.lines(), expected);
                assert_eq!(flipped.binary_index(), reference_q(expected));
                assert_eq!(reference_q(expected), reference_q(lines) ^ (1 << (6 - k)));
                assert_eq!(flipped.flip_line(k).unwrap(), hexagram);
            }
        }
    }

    #[test]
    fn named_fixtures_and_trigrams_match_q_convention() {
        let qian = Trigram::from_num(1).unwrap();
        let kun = Trigram::from_num(8).unwrap();
        // Tai: upper Kun (000), lower Qian (111) -> bottom-first [1,1,1,0,0,0] -> Q = 56
        let tai = Hexagram::from_trigrams(kun, qian);
        assert_eq!(tai.binary_index(), 56);
        assert_eq!(tai.bits_top_to_bottom(), "000111");
        assert_eq!(tai.upper_trigram_num(), 8);
        assert_eq!(tai.lower_trigram_num(), 1);

        // Pi: upper Qian (111), lower Kun (000) -> bottom-first [0,0,0,1,1,1] -> Q = 7
        let pi = Hexagram::from_trigrams(qian, kun);
        assert_eq!(pi.binary_index(), 7);
        assert_eq!(pi.bits_top_to_bottom(), "111000");
        assert_eq!(pi.upper_trigram_num(), 1);
        assert_eq!(pi.lower_trigram_num(), 8);

        // Fu: [1,0,0,0,0,0] -> Q = 32; Bo: [0,0,0,0,0,1] -> Q = 1
        assert_eq!(
            Hexagram::from_binary_index(0)
                .unwrap()
                .flip_line(1)
                .unwrap()
                .binary_index(),
            32
        );
        assert_eq!(
            Hexagram::from_binary_index(0)
                .unwrap()
                .flip_line(6)
                .unwrap()
                .binary_index(),
            1
        );

        // Qian=63, Kun=0, Jiji=42, Weiji=21, Jie=50
        assert_eq!(Hexagram::from_trigrams(qian, qian).binary_index(), 63);
        assert_eq!(Hexagram::from_trigrams(kun, kun).binary_index(), 0);
        let jiji = Hexagram::from_binary_index(42).unwrap();
        assert_eq!(jiji.lines(), [1, 0, 1, 0, 1, 0]);
        assert_eq!(jiji.mutual().binary_index(), 21); // Weiji

        // Jie: upper Kan (6 -> [0,1,0]), lower Dui (2 -> [1,1,0]) -> [1,1,0,0,1,0] -> Q = 32+16+2 = 50
        let jie =
            Hexagram::from_trigrams(Trigram::from_num(6).unwrap(), Trigram::from_num(2).unwrap());
        assert_eq!(jie.binary_index(), 50);

        // Ge (49) -> Xian (31) on line 1: Ge upper Dui (2 -> [1,1,0]), lower Li (3 -> [1,0,1]) -> [1,0,1,1,1,0] -> Q=46 -> flip 1 -> [0,0,1,1,1,0] -> Q=14
        let ge =
            Hexagram::from_trigrams(Trigram::from_num(2).unwrap(), Trigram::from_num(3).unwrap());
        assert_eq!(ge.binary_index(), 46);
        assert_eq!(ge.flip_line(1).unwrap().binary_index(), 14);
    }
}
