//! Plum Blossom Ti/Yong (體用) Five-Element analysis and enriched reading builder.

use crate::{CoreError, CoreResult};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalog::{HexagramMeta, TrigramMeta, WuXing, hexagram_meta};
use super::types::{Hexagram, IchingSignal};

/// Five-Element interaction between `Ti` (subject/base) and `Yong` (environment/change).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ElementRelation {
    /// Yong generates Ti (用生體) — external environment nourishes the core state.
    GeneratesTi,
    /// Yong matches Ti (比和) — resonant, harmonious reinforcement.
    HarmonizesTi,
    /// Ti overcomes Yong (體克用) — core state masters/absorbs external movement.
    TiOvercomes,
    /// Ti generates Yong (體生用) — internal energy leaks outward / dissipates.
    DrainsTi,
    /// Yong overcomes Ti (用克體) — external friction / pressure against the core state.
    PressuresTi,
}

impl ElementRelation {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GeneratesTi => "generates_ti",
            Self::HarmonizesTi => "harmonizes_ti",
            Self::TiOvercomes => "ti_overcomes",
            Self::DrainsTi => "drains_ti",
            Self::PressuresTi => "pressures_ti",
        }
    }

    pub const fn chinese(self) -> &'static str {
        match self {
            Self::GeneratesTi => "用生體",
            Self::HarmonizesTi => "比和",
            Self::TiOvercomes => "體克用",
            Self::DrainsTi => "體生用",
            Self::PressuresTi => "用克體",
        }
    }

    pub const fn short_en(self) -> &'static str {
        match self {
            Self::GeneratesTi => "support",
            Self::HarmonizesTi => "align",
            Self::TiOvercomes => "advance",
            Self::DrainsTi => "drain",
            Self::PressuresTi => "pressure",
        }
    }

    pub const fn meaning(self) -> &'static str {
        match self {
            Self::GeneratesTi => "external environment nourishes and supports the base state",
            Self::HarmonizesTi => "resonant harmony; momentum reinforces the base smoothly",
            Self::TiOvercomes => "base state commands and masters external movement",
            Self::DrainsTi => "base energy is expended outward; gradual exhaustion risk",
            Self::PressuresTi => "external environment creates friction or headwind on the base",
        }
    }
}

const fn generates(source: WuXing, target: WuXing) -> bool {
    matches!(
        (source, target),
        (WuXing::Wood, WuXing::Fire)
            | (WuXing::Fire, WuXing::Earth)
            | (WuXing::Earth, WuXing::Metal)
            | (WuXing::Metal, WuXing::Water)
            | (WuXing::Water, WuXing::Wood)
    )
}

const fn overcomes(source: WuXing, target: WuXing) -> bool {
    matches!(
        (source, target),
        (WuXing::Wood, WuXing::Earth)
            | (WuXing::Earth, WuXing::Water)
            | (WuXing::Water, WuXing::Fire)
            | (WuXing::Fire, WuXing::Metal)
            | (WuXing::Metal, WuXing::Wood)
    )
}

/// Evaluates how `other` (Yong / Mutual trigram) interacts with `ti` (subject trigram).
pub const fn relation_to_ti(ti: WuXing, other: WuXing) -> ElementRelation {
    if ti as u8 == other as u8 {
        ElementRelation::HarmonizesTi
    } else if generates(other, ti) {
        ElementRelation::GeneratesTi
    } else if overcomes(ti, other) {
        ElementRelation::TiOvercomes
    } else if generates(ti, other) {
        ElementRelation::DrainsTi
    } else {
        ElementRelation::PressuresTi
    }
}

/// Classical trigram description serialized for tools.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EnrichedTrigram {
    pub num: u8,
    pub symbol: String,
    pub name: String,
    pub nature: String,
    pub element: WuXing,
}

impl EnrichedTrigram {
    fn from_meta(meta: &TrigramMeta) -> Self {
        Self {
            num: meta.num,
            symbol: meta.symbol.to_string(),
            name: format!("{} {}", meta.chinese, meta.pinyin),
            nature: meta.nature.to_owned(),
            element: meta.element,
        }
    }
}

/// Structured hexagram reading for LLM and chart consumers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EnrichedHexagram {
    pub q: u8,
    pub energy: f64,
    pub king_wen: u8,
    pub glyph: String,
    pub name: String,
    pub bits_top_to_bottom: String,
    pub yang_count: u8,
    pub upper: EnrichedTrigram,
    pub lower: EnrichedTrigram,
    pub archetype: String,
}

impl EnrichedHexagram {
    fn from_meta_and_energy(meta: &HexagramMeta, energy: f64) -> Self {
        Self {
            q: meta.q,
            energy,
            king_wen: meta.king_wen,
            glyph: meta.glyph().to_string(),
            name: format!("{} {} ({})", meta.chinese, meta.pinyin, meta.english),
            bits_top_to_bottom: meta.bits_top_to_bottom(),
            yang_count: meta.yang_count(),
            upper: EnrichedTrigram::from_meta(meta.upper()),
            lower: EnrichedTrigram::from_meta(meta.lower()),
            archetype: meta.archetype.to_owned(),
        }
    }
}

/// Positional meaning of the moving line (`1` = bottom, `6` = top).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MovingLineStage {
    pub line: u8,
    pub position: String,
    pub role: String,
}

impl MovingLineStage {
    pub fn from_line(line: u8) -> CoreResult<Self> {
        let (position, role) = match line {
            1 => ("bottom_root", "nascent impulse emerging from the base"),
            2 => ("inner_center", "internal equilibrium taking shape"),
            3 => (
                "lower_threshold",
                "transition strain at the inner-to-outer boundary",
            ),
            4 => ("upper_entry", "initial contact with the outer environment"),
            5 => (
                "sovereign_peak",
                "governing center and peak public visibility",
            ),
            6 => (
                "climax_reversal",
                "mature extreme poised for exhaustion or reversal",
            ),
            _ => return Err(CoreError::Validation("moving line must be 1..=6".into())),
        };
        Ok(Self {
            line,
            position: position.to_owned(),
            role: role.to_owned(),
        })
    }
}

/// Plum Blossom Ti/Yong (體用) Wu Xing arc across Original -> Mutual -> Transformed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TiYongReading {
    pub ti_position: String,
    pub ti: EnrichedTrigram,
    pub yong: EnrichedTrigram,
    pub original_relation: ElementRelation,
    pub mutual_lower_relation: ElementRelation,
    pub mutual_upper_relation: ElementRelation,
    pub transformed_yong: EnrichedTrigram,
    pub transformed_relation: ElementRelation,
    pub phase_arc: String,
    pub chart_summary: String,
}

/// Complete enriched Plum Blossom reading combining structure, archetype, and Ti/Yong arc.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EnrichedIchingReading {
    pub original: EnrichedHexagram,
    pub mutual: EnrichedHexagram,
    pub transformed: Option<EnrichedHexagram>,
    pub moving_line: Option<MovingLineStage>,
    pub ti_yong: Option<TiYongReading>,
}

/// Enriches a raw `IchingSignal` with classical metadata and Plum Blossom Ti/Yong dynamics.
pub fn enrich_signal(signal: IchingSignal) -> CoreResult<EnrichedIchingReading> {
    let orig_meta = hexagram_meta(signal.original.hexagram())?;
    let mut_meta = hexagram_meta(signal.mutual.hexagram())?;
    let trans_meta = signal
        .transformed
        .map(|h| hexagram_meta(h.hexagram()))
        .transpose()?;

    let original = EnrichedHexagram::from_meta_and_energy(orig_meta, signal.original.energy());
    let mutual = EnrichedHexagram::from_meta_and_energy(mut_meta, signal.mutual.energy());
    let transformed = match (signal.transformed, trans_meta) {
        (Some(ch), Some(meta)) => Some(EnrichedHexagram::from_meta_and_energy(meta, ch.energy())),
        _ => None,
    };

    let (moving_line, ti_yong) = match signal.moving_line {
        Some(line) => {
            let stage = MovingLineStage::from_line(line)?;
            let trans_meta = match trans_meta {
                Some(meta) => meta,
                None => {
                    let flipped = Hexagram::from_binary_index(orig_meta.q)?.flip_line(line)?;
                    hexagram_meta(flipped.binary_index())?
                }
            };
            let (ti_pos, ti_meta, yong_meta, trans_yong_meta) = if line <= 3 {
                (
                    "upper",
                    orig_meta.upper(),
                    orig_meta.lower(),
                    trans_meta.lower(),
                )
            } else {
                (
                    "lower",
                    orig_meta.lower(),
                    orig_meta.upper(),
                    trans_meta.upper(),
                )
            };
            let orig_rel = relation_to_ti(ti_meta.element, yong_meta.element);
            let mut_low_rel = relation_to_ti(ti_meta.element, mut_meta.lower().element);
            let mut_high_rel = relation_to_ti(ti_meta.element, mut_meta.upper().element);
            let trans_rel = relation_to_ti(ti_meta.element, trans_yong_meta.element);

            let phase_arc = format!(
                "{}({}) -> {}/{}-{} -> {}({})",
                orig_rel.chinese(),
                orig_rel.short_en(),
                mut_low_rel.short_en(),
                mut_high_rel.short_en(),
                mut_meta.pinyin,
                trans_rel.chinese(),
                trans_rel.short_en()
            );
            let chart_summary = format!(
                "Ti:{}({}) · {}→{}",
                ti_meta.chinese,
                ti_meta.element.chinese(),
                orig_rel.short_en(),
                trans_rel.short_en()
            );

            (
                Some(stage),
                Some(TiYongReading {
                    ti_position: ti_pos.to_owned(),
                    ti: EnrichedTrigram::from_meta(ti_meta),
                    yong: EnrichedTrigram::from_meta(yong_meta),
                    original_relation: orig_rel,
                    mutual_lower_relation: mut_low_rel,
                    mutual_upper_relation: mut_high_rel,
                    transformed_yong: EnrichedTrigram::from_meta(trans_yong_meta),
                    transformed_relation: trans_rel,
                    phase_arc,
                    chart_summary,
                }),
            )
        }
        None => (None, None),
    };

    Ok(EnrichedIchingReading {
        original,
        mutual,
        transformed,
        moving_line,
        ti_yong,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ta::iching::plum_blossom_signal;
    use chrono::{TimeZone, Utc};

    #[test]
    fn all_25_wuxing_pairs_resolve_correctly() {
        let elements = [
            WuXing::Wood,
            WuXing::Fire,
            WuXing::Earth,
            WuXing::Metal,
            WuXing::Water,
        ];
        for (i, &ti) in elements.iter().enumerate() {
            assert_eq!(relation_to_ti(ti, ti), ElementRelation::HarmonizesTi);
            assert_eq!(
                relation_to_ti(ti, elements[(i + 4) % 5]),
                ElementRelation::GeneratesTi
            );
            assert_eq!(
                relation_to_ti(ti, elements[(i + 2) % 5]),
                ElementRelation::TiOvercomes
            );
            assert_eq!(
                relation_to_ti(ti, elements[(i + 1) % 5]),
                ElementRelation::DrainsTi
            );
            assert_eq!(
                relation_to_ti(ti, elements[(i + 3) % 5]),
                ElementRelation::PressuresTi
            );
        }
    }

    #[test]
    fn enriches_lunar_new_year_2024_with_ti_yong_and_moving_line_stage() {
        let dt = Utc.with_ymd_and_hms(2024, 2, 10, 0, 0, 0).unwrap();
        let signal = plum_blossom_signal(dt).unwrap();
        let reading = enrich_signal(signal).unwrap();
        // Moving line 6 => Ti is lower, Yong is upper
        let ti_yong = reading.ti_yong.as_ref().unwrap();
        assert_eq!(ti_yong.ti_position, "lower");
        assert_eq!(reading.moving_line.as_ref().unwrap().line, 6);
        assert_eq!(reading.moving_line_position(), Some("climax_reversal"));
        assert!(!reading.original.glyph.is_empty());
        assert!(!ti_yong.chart_summary.is_empty());
    }

    impl EnrichedIchingReading {
        fn moving_line_position(&self) -> Option<&str> {
            self.moving_line.as_ref().map(|m| m.position.as_str())
        }
    }
}
