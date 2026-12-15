use litetok_runtime::binding;
use napi::Status;

/// A result that fails with [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Every error the JavaScript API throws, as an `Error` whose `code` is `"InvalidArg"`. The
/// cases and messages are [`litetok_runtime::binding::Error`], shared with the other bindings.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct Error(#[from] pub binding::Error);

impl From<litetok_runtime::Error> for Error {
    fn from(error: litetok_runtime::Error) -> Self {
        Self(error.into())
    }
}

impl From<Error> for napi::Error {
    fn from(error: Error) -> Self {
        napi::Error::new(Status::InvalidArg, error.to_string())
    }
}

/// A binding result as the one `#[napi]` functions return.
pub(crate) fn js<T, E: Into<Error>>(result: Result<T, E>) -> napi::Result<T> {
    result.map_err(|error| error.into().into())
}

/// A count as a JavaScript number. Counts never exceed the text's byte length, which fits `i32`
/// for estimates; exact counts of longer texts saturate.
#[cfg(any(feature = "estimate", feature = "exact"))]
pub(crate) fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}
