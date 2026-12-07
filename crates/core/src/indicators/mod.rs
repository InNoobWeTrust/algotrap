//! Shared indicator graph, I-Ching trajectory projection, gap-zone extraction, and chart records.

pub mod chart_rows;
pub mod config;
pub mod gap_zones;
pub mod graph;
pub mod iching;

pub use chart_rows::build_chart_rows;
pub use config::{GapZoneConfig, IndicatorName, IndicatorPeriods, RiskProfile};
pub use gap_zones::{GapZoneRecord, extract_recent_gap_zones};
pub use graph::{IndicatorRow, compute_indicators};
pub use iching::{IchingBarRow, compute_iching_forecast, compute_iching_trajectory};
