use core::fmt;

/// Why a fallible token-count estimate failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstimateError {
    /// Input (or accumulated prefix) exceeds `i32::MAX` bytes.
    TextTooLong,
    /// A single-user-message estimate was requested for empty text.
    EmptyMessage,
}

impl fmt::Display for EstimateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TextTooLong => f.write_str("text is longer than the estimator accepts"),
            Self::EmptyMessage => f.write_str("expected a nonempty user message"),
        }
    }
}

impl core::error::Error for EstimateError {}
