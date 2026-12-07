//! Plum Blossom I-Ching casting, classical catalog, Ti/Yong dynamics, and horizon forecasts.

mod calendar;
pub mod catalog;
pub mod forecast;
mod plum_blossom;
pub mod signal;
pub mod ti_yong;
pub mod trajectory;
pub mod types;

pub use catalog::{HexagramMeta, TrigramMeta, WuXing, hexagram_meta, trigram_meta};
pub use forecast::{
    IchingForecastBar, IchingNextShift, IchingRenderedPane3Values, find_next_cycle_shift,
    format_cycle_summary, materialize_iching_forecast,
};
pub use signal::{plum_blossom_signal, plum_blossom_signal_with_policy};
pub use ti_yong::{
    ElementRelation, EnrichedHexagram, EnrichedIchingReading, EnrichedTrigram, MovingLineStage,
    TiYongReading, enrich_signal, relation_to_ti,
};
pub use trajectory::{IchingBarTrajectory, iching_bar_trajectory};
pub use types::{Hexagram, HexagramEnergy, IchingSignal, LeapMonthPolicy, TIME_POLICY_ID, Trigram};
