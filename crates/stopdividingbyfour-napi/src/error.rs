use napi::{JsValue, Status};
use stopdividingbyfour_runtime::binding;

/// A result that fails with [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Every error the JavaScript API throws, as an `Error` whose `code` is `"InvalidArg"`. The
/// cases and messages are shared with the other bindings.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A checked runtime operation failed.
    #[error(transparent)]
    Binding(#[from] binding::Error),
    /// A provider body has no estimate.
    #[cfg(feature = "providers")]
    #[error(transparent)]
    Provider(#[from] stopdividingbyfour_providers::Error),
}

impl From<stopdividingbyfour_runtime::Error> for Error {
    fn from(error: stopdividingbyfour_runtime::Error) -> Self {
        Self::Binding(error.into())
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

/// A count as a JavaScript number, capped as [`binding::js_count`] describes.
pub(crate) fn count(n: usize) -> u32 {
    binding::js_count(n) as u32
}

/// Slices `bytes` to `..len` when a prefix length is given, returning `InvalidArg` if out of bounds.
#[cfg(feature = "estimate")]
pub(crate) fn slice_bytes(bytes: &[u8], len: Option<u32>) -> napi::Result<&[u8]> {
    match len {
        Some(len) => bytes
            .get(..len as usize)
            .ok_or_else(|| napi::Error::new(Status::InvalidArg, "slice length out of bounds")),
        None => Ok(bytes),
    }
}

/// Reads a JavaScript string into a stack buffer when it fits (< 124 UTF-8 bytes),
/// avoiding a heap allocation for short identifiers like tokenizer and model names.
pub(crate) fn with_js_str<T>(
    env: napi::Env,
    value: napi::JsString<'_>,
    f: impl FnOnce(&str) -> napi::Result<T>,
) -> napi::Result<T> {
    let mut stack = [0u8; 128];
    let mut written = 0usize;
    let status = unsafe {
        napi::sys::napi_get_value_string_utf8(
            env.raw(),
            value.raw(),
            stack.as_mut_ptr().cast(),
            stack.len(),
            &mut written,
        )
    };
    if status == napi::sys::Status::napi_string_expected {
        return Err(napi::Error::new(Status::InvalidArg, "expected a string"));
    }
    if status != napi::sys::Status::napi_ok {
        return Err(napi::Error::from_status(Status::from(status)));
    }
    // A UTF-8 scalar is at most 4 bytes plus the NUL terminator, so if `written < 124`
    // the entire string fit in the 128-byte stack buffer without truncation.
    if written < stack.len() - 4 {
        // SAFETY: `napi_get_value_string_utf8` always writes valid UTF-8.
        let s = unsafe { std::str::from_utf8_unchecked(&stack[..written]) };
        return f(s);
    }
    let owned = value.into_utf8()?;
    f(owned.as_str()?)
}
