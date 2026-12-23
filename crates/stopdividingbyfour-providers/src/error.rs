/// A result that fails with [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Why a provider body has no estimate.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The body is not JSON of the API's shape.
    #[error("invalid request body: {0}")]
    Json(#[from] serde_json::Error),
    /// Content whose tokens cannot be known from the body.
    #[error("{path}: {reason}")]
    Unsupported {
        /// Where the content is, such as `messages[0].content[1]`.
        path: String,
        /// Why it cannot be counted.
        reason: &'static str,
    },
    /// The texts are longer than `i32::MAX` bytes in total.
    #[error("{}", stopdividingbyfour_runtime::binding::messages::TEXT_TOO_LONG)]
    TextTooLong,
    /// A definition of custom models has the wrong shape.
    #[error("invalid custom models: {0}")]
    Definition(String),
    /// A custom model cannot be used.
    #[error(transparent)]
    CustomModel(#[from] stopdividingbyfour_runtime::CustomModelError),
    /// A registry file has the wrong shape.
    #[error("invalid registry: {0}")]
    Registry(String),
    /// A registry file could not be downloaded.
    #[error("cannot fetch the registry: {0}")]
    Fetch(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// [`crate::OFFLINE_VARIABLE`] blocks downloads.
    #[error("cannot fetch the registry: STOPDIVIDINGBYFOUR_OFFLINE is set")]
    Offline,
    /// The model is unknown, or does not count this kind of content.
    #[error(transparent)]
    Runtime(#[from] stopdividingbyfour_runtime::Error),
}
