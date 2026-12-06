use thiserror::Error;

/// Errors raised while validating or rendering a chart document.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ChartContractError {
    #[error("non-increasing timestamp at index {index}: previous={previous}, current={current}")]
    NonIncreasingTimestamp {
        index: usize,
        previous: i64,
        current: i64,
    },
    #[error("invalid record time at index {index}")]
    InvalidRecordTime { index: usize },
    #[error("invalid gap bounds at index {index}")]
    InvalidGapBounds { index: usize },
    #[error("dataset is empty")]
    EmptyDataset,
    #[error("registry is empty")]
    EmptyRegistry,
    #[error("unsupported version {found} (expected {supported})")]
    UnsupportedVersion { found: u32, supported: u32 },
    #[error("invalid empty {field}")]
    InvalidIdentity { field: &'static str },
    #[error("JSON serialization failed: {message}")]
    JsonSerialization { message: String },
}

impl ChartContractError {
    pub(crate) fn json(error: serde_json::Error) -> Self {
        Self::JsonSerialization {
            message: error.to_string(),
        }
    }
}
