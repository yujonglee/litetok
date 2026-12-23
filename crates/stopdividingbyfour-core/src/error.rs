/// Why a fallible token-count estimate failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EstimateError {
    /// Input (or accumulated prefix) exceeds `i32::MAX` bytes.
    #[error("text is longer than the estimator accepts")]
    TextTooLong,
    /// A single-user-message estimate was requested for empty text.
    #[error("expected a nonempty user message")]
    EmptyMessage,
}
