//! Classical Xiantian trigram, King Wen 64-hexagram, and Wu Xing lookup tables.

use std::fmt::{Display, Formatter, Result as FmtResult};

use crate::{CoreError, CoreResult};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Five Phases (Wu Xing) governing trigram interaction in Plum Blossom casting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WuXing {
    Wood,
    Fire,
    Earth,
    Metal,
    Water,
}

impl WuXing {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wood => "wood",
            Self::Fire => "fire",
            Self::Earth => "earth",
            Self::Metal => "metal",
            Self::Water => "water",
        }
    }

    pub const fn chinese(self) -> &'static str {
        match self {
            Self::Wood => "木",
            Self::Fire => "火",
            Self::Earth => "土",
            Self::Metal => "金",
            Self::Water => "水",
        }
    }
}

impl Display for WuXing {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(self.as_str())
    }
}

/// Classical metadata for one Xiantian trigram (`1..=8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrigramMeta {
    pub num: u8,
    pub symbol: char,
    pub chinese: &'static str,
    pub pinyin: &'static str,
    pub nature: &'static str,
    pub element: WuXing,
    pub quality: &'static str,
}

/// Classical metadata for one King Wen hexagram indexed by bottom-line MSB `Q` (`0..=63`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HexagramMeta {
    pub king_wen: u8,
    pub q: u8,
    pub upper_num: u8,
    pub lower_num: u8,
    pub chinese: &'static str,
    pub pinyin: &'static str,
    pub english: &'static str,
    pub archetype: &'static str,
}

/// Eight Xiantian trigrams in canonical `1..=8` order.
pub const TRIGRAMS: [TrigramMeta; 8] = [
    TrigramMeta {
        num: 1,
        symbol: '☰',
        chinese: "乾",
        pinyin: "Qian",
        nature: "Heaven",
        element: WuXing::Metal,
        quality: "pure initiative, expansion, conviction",
    },
    TrigramMeta {
        num: 2,
        symbol: '☱',
        chinese: "兌",
        pinyin: "Dui",
        nature: "Lake",
        element: WuXing::Metal,
        quality: "exchange, expression, openness, surface release",
    },
    TrigramMeta {
        num: 3,
        symbol: '☲',
        chinese: "離",
        pinyin: "Li",
        nature: "Fire",
        element: WuXing::Fire,
        quality: "clarity, visibility, heat, attention",
    },
    TrigramMeta {
        num: 4,
        symbol: '☳',
        chinese: "震",
        pinyin: "Zhen",
        nature: "Thunder",
        element: WuXing::Wood,
        quality: "shock, impulse, sudden ignition",
    },
    TrigramMeta {
        num: 5,
        symbol: '☴',
        chinese: "巽",
        pinyin: "Xun",
        nature: "Wind",
        element: WuXing::Wood,
        quality: "penetration, gradual diffusion, adaptation",
    },
    TrigramMeta {
        num: 6,
        symbol: '☵',
        chinese: "坎",
        pinyin: "Kan",
        nature: "Water",
        element: WuXing::Water,
        quality: "depth, liquidity, hidden risk, flow",
    },
    TrigramMeta {
        num: 7,
        symbol: '☶',
        chinese: "艮",
        pinyin: "Gen",
        nature: "Mountain",
        element: WuXing::Earth,
        quality: "stillness, resistance, boundary, pause",
    },
    TrigramMeta {
        num: 8,
        symbol: '☷',
        chinese: "坤",
        pinyin: "Kun",
        nature: "Earth",
        element: WuXing::Earth,
        quality: "receptivity, absorption, consolidation",
    },
];

const fn hex_q(upper_num: u8, lower_num: u8) -> u8 {
    ((8 - lower_num) << 3) | (8 - upper_num)
}

const fn kw_entry(
    king_wen: u8,
    upper_num: u8,
    lower_num: u8,
    chinese: &'static str,
    pinyin: &'static str,
    english: &'static str,
    archetype: &'static str,
) -> HexagramMeta {
    HexagramMeta {
        king_wen,
        q: hex_q(upper_num, lower_num),
        upper_num,
        lower_num,
        chinese,
        pinyin,
        english,
        archetype,
    }
}

/// All 64 hexagrams in King Wen `1..=64` sequence.
pub const HEXAGRAMS_BY_KW: [HexagramMeta; 64] = [
    kw_entry(
        1,
        1,
        1,
        "乾",
        "Qian",
        "Creative",
        "peak yang drive; strong initiative risking overextension",
    ),
    kw_entry(
        2,
        8,
        8,
        "坤",
        "Kun",
        "Receptive",
        "peak yin absorption; patient base-building and yielding",
    ),
    kw_entry(
        3,
        6,
        4,
        "屯",
        "Zhun",
        "Initial Difficulty",
        "turbulent birth; early energy meets friction before order",
    ),
    kw_entry(
        4,
        7,
        6,
        "蒙",
        "Meng",
        "Youthful Folly",
        "foggy uncertainty; unformed direction awaiting clarity",
    ),
    kw_entry(
        5,
        6,
        1,
        "需",
        "Xu",
        "Waiting",
        "strength poised before risk; patience until timing aligns",
    ),
    kw_entry(
        6,
        1,
        6,
        "訟",
        "Song",
        "Conflict",
        "opposing drives; tug-of-war favoring caution over forcing",
    ),
    kw_entry(
        7,
        8,
        6,
        "師",
        "Shi",
        "The Army",
        "mobilized latent force; disciplined focus amid risk",
    ),
    kw_entry(
        8,
        6,
        8,
        "比",
        "Bi",
        "Holding Together",
        "cohesion and alignment; crowd gathering around consensus",
    ),
    kw_entry(
        9,
        5,
        1,
        "小畜",
        "Xiao Chu",
        "Small Taming",
        "gentle restraint on strong drive; minor pause before release",
    ),
    kw_entry(
        10,
        1,
        2,
        "履",
        "Lu",
        "Treading",
        "delicate step amid power; disciplined execution under scrutiny",
    ),
    kw_entry(
        11,
        8,
        1,
        "泰",
        "Tai",
        "Peace",
        "heaven-earth harmony; rising impulse supported by receptive flow",
    ),
    kw_entry(
        12,
        1,
        8,
        "否",
        "Pi",
        "Standstill",
        "separation and stagnation; surface drive detached from base",
    ),
    kw_entry(
        13,
        1,
        3,
        "同人",
        "Tong Ren",
        "Fellowship",
        "broad alignment of sentiment; transparent shared direction",
    ),
    kw_entry(
        14,
        3,
        1,
        "大有",
        "Da You",
        "Great Possession",
        "abundant momentum and clarity; high-visibility strength",
    ),
    kw_entry(
        15,
        8,
        7,
        "謙",
        "Qian",
        "Modesty",
        "restraint beneath the surface; balanced, low-ego equilibrium",
    ),
    kw_entry(
        16,
        4,
        8,
        "豫",
        "Yu",
        "Enthusiasm",
        "collective excitement stirring; sentiment awakening from rest",
    ),
    kw_entry(
        17,
        2,
        4,
        "隨",
        "Sui",
        "Following",
        "adaptive flow with the prevailing impulse; flexible alignment",
    ),
    kw_entry(
        18,
        7,
        5,
        "蠱",
        "Gu",
        "Work on Decayed",
        "clearing stagnation; structural repair after complacency",
    ),
    kw_entry(
        19,
        8,
        2,
        "臨",
        "Lin",
        "Approach",
        "expanding participation; rising tide approaching prominence",
    ),
    kw_entry(
        20,
        5,
        8,
        "觀",
        "Guan",
        "Contemplation",
        "watchful detachment; crowd observing rather than committing",
    ),
    kw_entry(
        21,
        3,
        4,
        "噬嗑",
        "Shi He",
        "Biting Through",
        "decisive breakthrough; clearing obstruction with sharp action",
    ),
    kw_entry(
        22,
        7,
        3,
        "賁",
        "Bi",
        "Grace",
        "surface polish over stillness; form stronger than thrust",
    ),
    kw_entry(
        23,
        7,
        8,
        "剝",
        "Bo",
        "Splitting Apart",
        "late-cycle erosion; last yang clinging at top before reset",
    ),
    kw_entry(
        24,
        8,
        4,
        "復",
        "Fu",
        "Return",
        "nascent yang returning at the base; quiet cycle inflection",
    ),
    kw_entry(
        25,
        1,
        4,
        "無妄",
        "Wu Wang",
        "Innocence",
        "unforced natural impulse; avoid chasing contrived narratives",
    ),
    kw_entry(
        26,
        7,
        1,
        "大畜",
        "Da Chu",
        "Great Taming",
        "stored energy held in check; coiled potential under resistance",
    ),
    kw_entry(
        27,
        7,
        4,
        "頤",
        "Yi",
        "Nourishment",
        "digesting prior moves; selective intake and energy conservation",
    ),
    kw_entry(
        28,
        2,
        5,
        "大過",
        "Da Guo",
        "Great Preponderance",
        "excessive load on weak supports; brittle extreme tension",
    ),
    kw_entry(
        29,
        6,
        6,
        "坎",
        "Kan",
        "The Abysmal",
        "compounded depth and hazard; volatility testing conviction",
    ),
    kw_entry(
        30,
        3,
        3,
        "離",
        "Li",
        "The Clinging",
        "heightened visibility and emotion; bright but dependent on fuel",
    ),
    kw_entry(
        31,
        2,
        7,
        "咸",
        "Xian",
        "Influence",
        "mutual attraction and sensitivity; sentiment responding rapidly",
    ),
    kw_entry(
        32,
        4,
        5,
        "恆",
        "Heng",
        "Duration",
        "steady persistence; prevailing regime continuing smoothly",
    ),
    kw_entry(
        33,
        1,
        7,
        "遯",
        "Dun",
        "Retreat",
        "strategic withdrawal; smart capital stepping back as yang ebbs",
    ),
    kw_entry(
        34,
        4,
        1,
        "大壯",
        "Da Zhuang",
        "Great Power",
        "forceful surge; strong upward drive needing discipline",
    ),
    kw_entry(
        35,
        3,
        8,
        "晉",
        "Jin",
        "Progress",
        "bright expansion over solid base; broad constructive sentiment",
    ),
    kw_entry(
        36,
        8,
        3,
        "明夷",
        "Ming Yi",
        "Darkening of Light",
        "clarity suppressed; defensive caution while light hides",
    ),
    kw_entry(
        37,
        5,
        3,
        "家人",
        "Jia Ren",
        "The Family",
        "internal order and cohesion; consolidation around core rules",
    ),
    kw_entry(
        38,
        3,
        2,
        "睽",
        "Kui",
        "Opposition",
        "diverging perspectives; mixed signals and tactical dispersion",
    ),
    kw_entry(
        39,
        6,
        7,
        "蹇",
        "Jian",
        "Obstruction",
        "blocked path ahead; pause and conserve rather than press",
    ),
    kw_entry(
        40,
        4,
        6,
        "解",
        "Xie",
        "Deliverance",
        "tension releasing; impasse clearing into movement",
    ),
    kw_entry(
        41,
        7,
        2,
        "損",
        "Sun",
        "Decrease",
        "trimming excess; reducing leverage to restore balance",
    ),
    kw_entry(
        42,
        5,
        4,
        "益",
        "Yi",
        "Increase",
        "wind fueling thunder; constructive expansion and inflow",
    ),
    kw_entry(
        43,
        2,
        1,
        "夬",
        "Guai",
        "Breakthrough",
        "decisive push against last resistance; climax risk near peak",
    ),
    kw_entry(
        44,
        1,
        5,
        "姤",
        "Gou",
        "Coming to Meet",
        "first yin entering beneath peak yang; subtle regime turn",
    ),
    kw_entry(
        45,
        2,
        8,
        "萃",
        "Cui",
        "Gathering Together",
        "concentration of liquidity and attention; crowded consensus",
    ),
    kw_entry(
        46,
        8,
        5,
        "升",
        "Sheng",
        "Pushing Upward",
        "steady organic ascent; patient accumulation bearing fruit",
    ),
    kw_entry(
        47,
        2,
        6,
        "困",
        "Kun",
        "Oppression",
        "exhaustion and constraint; squeezed liquidity testing patience",
    ),
    kw_entry(
        48,
        6,
        5,
        "井",
        "Jing",
        "The Well",
        "deep stable source; underlying value unchanged by surface noise",
    ),
    kw_entry(
        49,
        2,
        3,
        "革",
        "Ge",
        "Revolution",
        "structural regime change; shedding old consensus",
    ),
    kw_entry(
        50,
        3,
        5,
        "鼎",
        "Ding",
        "The Cauldron",
        "refining and stabilizing new order; constructive transformation",
    ),
    kw_entry(
        51,
        4,
        4,
        "震",
        "Zhen",
        "The Arousing",
        "sharp shock awakening complacency; sudden volatility spike",
    ),
    kw_entry(
        52,
        7,
        7,
        "艮",
        "Gen",
        "Keeping Still",
        "firm halt and boundary; range-bound pause and reflection",
    ),
    kw_entry(
        53,
        5,
        7,
        "漸",
        "Jian",
        "Development",
        "orderly step-by-step maturation; measured trend formation",
    ),
    kw_entry(
        54,
        4,
        2,
        "歸妹",
        "Gui Mei",
        "Marrying Maiden",
        "impulsive mismatched action; caution against reactive chasing",
    ),
    kw_entry(
        55,
        4,
        3,
        "豐",
        "Feng",
        "Abundance",
        "peak brightness and activity; zenith warning of looming fade",
    ),
    kw_entry(
        56,
        3,
        7,
        "旅",
        "Lu",
        "The Wanderer",
        "unsettled transition; light commitment in unfamiliar territory",
    ),
    kw_entry(
        57,
        5,
        5,
        "巽",
        "Xun",
        "The Gentle",
        "quiet persistent influence; subtle positioning shifts",
    ),
    kw_entry(
        58,
        2,
        2,
        "兌",
        "Dui",
        "The Joyous",
        "buoyant sentiment and chatter; watch for complacency",
    ),
    kw_entry(
        59,
        5,
        6,
        "渙",
        "Huan",
        "Dispersion",
        "dissolving rigidity and fear; liquidity spreading outward",
    ),
    kw_entry(
        60,
        6,
        2,
        "節",
        "Jie",
        "Limitation",
        "healthy containment; bounds preventing excess",
    ),
    kw_entry(
        61,
        5,
        2,
        "中孚",
        "Zhong Fu",
        "Inner Truth",
        "sincere alignment between center and surface; high conviction",
    ),
    kw_entry(
        62,
        4,
        7,
        "小過",
        "Xiao Guo",
        "Small Exceeding",
        "minor overshoot under caution; small nimble steps over grand bets",
    ),
    kw_entry(
        63,
        6,
        3,
        "既濟",
        "Ji Ji",
        "After Completion",
        "balanced equilibrium achieved; guard against subtle complacency",
    ),
    kw_entry(
        64,
        3,
        6,
        "未濟",
        "Wei Ji",
        "Before Completion",
        "unfinished transition; open potential requiring careful pacing",
    ),
];

const KW_INDEX_BY_Q: [u8; 64] = {
    let mut table = [255u8; 64];
    let mut idx = 0;
    while idx < 64 {
        let q = HEXAGRAMS_BY_KW[idx].q as usize;
        table[q] = idx as u8;
        idx += 1;
    }
    table
};

impl HexagramMeta {
    /// Unicode Yijing hexagram character (`U+4DC0..=U+4DFF`).
    pub const fn glyph(&self) -> char {
        match char::from_u32(0x4DC0 + (self.king_wen as u32) - 1) {
            Some(ch) => ch,
            None => '?',
        }
    }

    /// Top-to-bottom six-character bit string (`1` = Yang, `0` = Yin).
    pub fn bits_top_to_bottom(&self) -> String {
        (0..6)
            .map(|bit| if (self.q >> bit) & 1 == 1 { '1' } else { '0' })
            .collect()
    }

    /// Count of Yang lines (`0..=6`).
    pub const fn yang_count(&self) -> u8 {
        self.q.count_ones() as u8
    }

    /// Upper trigram metadata (lines 4–6).
    pub const fn upper(&self) -> &'static TrigramMeta {
        &TRIGRAMS[(self.upper_num - 1) as usize]
    }

    /// Lower trigram metadata (lines 1–3).
    pub const fn lower(&self) -> &'static TrigramMeta {
        &TRIGRAMS[(self.lower_num - 1) as usize]
    }

    /// Compact label for charts and summaries, e.g. `"䷗ 復 Fu"`.
    pub fn compact_label(&self) -> String {
        format!("{} {} {}", self.glyph(), self.chinese, self.pinyin)
    }

    /// Descriptive label, e.g. `"䷗ #24 復 Fu (Return)"`.
    pub fn short_label(&self) -> String {
        format!(
            "{} #{} {} {} ({})",
            self.glyph(),
            self.king_wen,
            self.chinese,
            self.pinyin,
            self.english
        )
    }
}

/// Looks up trigram metadata by Xiantian number (`1..=8`).
pub fn trigram_meta(num: u8) -> CoreResult<&'static TrigramMeta> {
    if !(1..=8).contains(&num) {
        return Err(CoreError::Validation("trigram number must be 1..=8".into()));
    }
    Ok(&TRIGRAMS[usize::from(num - 1)])
}

/// Looks up hexagram metadata by bottom-line MSB `Q` (`0..=63`).
pub fn hexagram_meta(q: u8) -> CoreResult<&'static HexagramMeta> {
    if q > 63 {
        return Err(CoreError::Validation("hexagram Q must be 0..=63".into()));
    }
    let idx = usize::from(KW_INDEX_BY_Q[usize::from(q)]);
    Ok(&HEXAGRAMS_BY_KW[idx])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ta::iching::types::Hexagram;

    #[test]
    fn all_64_hexagrams_form_exact_q_and_king_wen_bijection() {
        let mut seen_q = [false; 64];
        for (i, meta) in HEXAGRAMS_BY_KW.iter().enumerate() {
            assert_eq!(usize::from(meta.king_wen), i + 1);
            assert!(
                !seen_q[usize::from(meta.q)],
                "duplicate Q {} at KW {}",
                meta.q,
                meta.king_wen
            );
            seen_q[usize::from(meta.q)] = true;
            let resolved = hexagram_meta(meta.q).unwrap();
            assert_eq!(resolved.king_wen, meta.king_wen);
            assert_eq!(
                Hexagram::from_binary_index(meta.q)
                    .unwrap()
                    .bits_top_to_bottom(),
                meta.bits_top_to_bottom()
            );
            assert_eq!(
                Hexagram::from_binary_index(meta.q)
                    .unwrap()
                    .upper_trigram_num(),
                meta.upper_num
            );
            assert_eq!(
                Hexagram::from_binary_index(meta.q)
                    .unwrap()
                    .lower_trigram_num(),
                meta.lower_num
            );
            let cp = meta.glyph() as u32;
            assert!((0x4DC0..=0x4DFF).contains(&cp));
        }
        assert!(seen_q.into_iter().all(|v| v));
        assert!(hexagram_meta(64).is_err());
        assert!(trigram_meta(0).is_err());
        assert!(trigram_meta(9).is_err());
    }

    #[test]
    fn twelve_sovereign_hexagrams_are_strictly_monotonic_in_q() {
        // Ascending Yang: Fu(24)->Lin(19)->Tai(11)->DaZhuang(34)->Guai(43)->Qian(1)
        let waxing_kw = [24u8, 19, 11, 34, 43, 1];
        let waxing_q: Vec<u8> = waxing_kw
            .iter()
            .map(|&kw| HEXAGRAMS_BY_KW[usize::from(kw - 1)].q)
            .collect();
        assert_eq!(waxing_q, vec![32, 48, 56, 60, 62, 63]);

        // Descending Yang: Gou(44)->Dun(33)->Pi(12)->Guan(20)->Bo(23)->Kun(2)
        let waning_kw = [44u8, 33, 12, 20, 23, 2];
        let waning_q: Vec<u8> = waning_kw
            .iter()
            .map(|&kw| HEXAGRAMS_BY_KW[usize::from(kw - 1)].q)
            .collect();
        assert_eq!(waning_q, vec![31, 15, 7, 3, 1, 0]);
    }
}
