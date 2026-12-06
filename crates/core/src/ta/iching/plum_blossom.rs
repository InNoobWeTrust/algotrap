//! Pure Plum Blossom casting over discrete lunar calendar inputs.

use super::types::{Hexagram, HexagramEnergy, Trigram};
use crate::{CoreError, CoreResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PlumBlossomInput {
    pub year_branch: u8,
    pub lunar_month: u8,
    pub lunar_day: u8,
    pub hour_branch: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PlumBlossomResult {
    pub original: HexagramEnergy,
    pub transformed: HexagramEnergy,
    pub mutual: HexagramEnergy,
    pub moving_line: u8,
}

pub(crate) fn compute_channels(input: PlumBlossomInput) -> CoreResult<PlumBlossomResult> {
    if !(1..=12).contains(&input.year_branch) {
        return Err(CoreError::Validation("year_branch must be 1..=12".into()));
    }
    if !(1..=12).contains(&input.lunar_month) {
        return Err(CoreError::Validation("lunar_month must be 1..=12".into()));
    }
    if !(1..=30).contains(&input.lunar_day) {
        return Err(CoreError::Validation("lunar_day must be 1..=30".into()));
    }
    if !(1..=12).contains(&input.hour_branch) {
        return Err(CoreError::Validation("hour_branch must be 1..=12".into()));
    }
    let s1: u32 =
        u32::from(input.year_branch) + u32::from(input.lunar_month) + u32::from(input.lunar_day);
    let s2: u32 = s1 + u32::from(input.hour_branch);
    let upper = Trigram::from_num_mod8(s1)?;
    let lower = Trigram::from_num_mod8(s2)?;
    let r = s2 % 6;
    let moving_line: u8 = if r == 0 { 6 } else { r as u8 };
    let original = Hexagram::from_trigrams(upper, lower);
    let transformed = original.flip_line(moving_line)?;
    let mutual = original.mutual();
    Ok(PlumBlossomResult {
        original: HexagramEnergy::new(original.binary_index())?,
        transformed: HexagramEnergy::new(transformed.binary_index())?,
        mutual: HexagramEnergy::new(mutual.binary_index())?,
        moving_line,
    })
}
