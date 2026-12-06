//! Plum Blossom I-Ching casting and bar-trajectory evaluation.

mod calendar;
mod plum_blossom;
pub mod signal;
pub mod trajectory;
pub mod types;

pub use signal::{plum_blossom_signal, plum_blossom_signal_with_policy};
pub use trajectory::{IchingBarTrajectory, iching_bar_trajectory};
pub use types::{HexagramEnergy, IchingSignal, LeapMonthPolicy, TIME_POLICY_ID};
