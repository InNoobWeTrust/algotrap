//! Shared market data models, exchange client, TA kernels, I-Ching casts, and indicator graph.

pub mod error;
pub mod exchange;
pub mod indicators;
pub mod model;
pub mod ta;
pub mod time_utils;

pub use error::{CoreError, CoreResult};
