use stopdividingbyfour_runtime::{
    binding, request_estimators, sniff_step, Audio, AudioCounter, BundledCatalog, EstimateError,
    Image, ImageCounter, ImageDetail, ImageFormat, ModelId, ModelResolver, PrefixEstimate,
    SniffError, SniffStep, Text, TextTokenizer, SNIFF_WINDOW,
};

/// A text longer than `i32::MAX` bytes.
const TOO_LONG: i32 = -1;
/// A single-user-message estimate asked for empty text.
const EMPTY: i32 = -2;
/// Model does not support the requested modality or is unknown.
const UNSUPPORTED: i32 = -3;
/// Image width or height was not an integer from 1 to `u32::MAX`.
const INVALID_DIMENSIONS: i32 = -4;
/// Image detail code was not recognized.
const INVALID_DETAIL: i32 = -5;
/// Image header bytes were unrecognized or malformed.
const INVALID_IMAGE: i32 = -6;
/// Image header bytes were truncated before dimensions could be read.
const TRUNCATED: i32 = -7;
/// Model is recognized for text, but its tokenizer is not compiled into this build.
const TEXT_UNCOMPILED: i32 = -8;
/// Audio duration was not a nonnegative safe integer.
const INVALID_DURATION: i32 = -9;
/// Not an error: the image sniffer needs the window at another offset.
const SEEK: i32 = -10;

// The host keeps a checkpoint as its bytes, at the start of memory it grew, and copies them back
// in before each call.
const _: () = assert!(align_of::<PrefixEstimate>() <= 16);
const _: () = assert!(!core::mem::needs_drop::<PrefixEstimate>());

/// Text to count. It need not be valid UTF-8.
///
/// # Safety
///
/// `ptr` and `len` describe bytes the host wrote into the module's memory.
unsafe fn bytes<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    core::slice::from_raw_parts(ptr, len)
}

fn tokenizer_at(index: usize) -> TextTokenizer {
    TextTokenizer::by_index(index).unwrap()
}

/// Text written to the host's buffer. Past the buffer's end it only measures.
struct Out {
    ptr: *mut u8,
    cap: usize,
    len: usize,
}

impl Out {
    fn push(&mut self, text: &str) {
        if text.len() <= self.cap.saturating_sub(self.len) {
            // SAFETY: the host owns `cap` bytes at `ptr`, and this range lies inside them.
            unsafe {
                core::ptr::copy_nonoverlapping(text.as_ptr(), self.ptr.add(self.len), text.len());
            }
        }
        self.len += text.len();
    }
}

/// Writes one `name family` line per text tokenizer, in index order, and returns their length. If
/// that is more than `cap`, the host calls again with a buffer that long.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn tokenizers(ptr: *mut u8, cap: usize) -> usize {
    let mut out = Out { ptr, cap, len: 0 };
    for tokenizer in TextTokenizer::all() {
        out.push(tokenizer.name());
        out.push(" ");
        out.push(tokenizer.family().as_str());
        out.push("\n");
    }
    out.len
}

/// Writes one provider model ID per line, in index order, as [`tokenizers`] does.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn request_models(ptr: *mut u8, cap: usize) -> usize {
    let mut out = Out { ptr, cap, len: 0 };
    for model in request_estimators() {
        out.push(model.id.as_str());
        out.push("\n");
    }
    out.len
}

/// Writes one image spec name per line, in index order.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn image_specs(ptr: *mut u8, cap: usize) -> usize {
    let mut out = Out { ptr, cap, len: 0 };
    for spec in ImageCounter::all() {
        out.push(spec.name());
        out.push("\n");
    }
    out.len
}

/// Writes one audio spec name per line, in index order.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn audio_specs(ptr: *mut u8, cap: usize) -> usize {
    let mut out = Out { ptr, cap, len: 0 };
    for spec in AudioCounter::all() {
        out.push(spec.name());
        out.push("\n");
    }
    out.len
}

/// Resolves a model ID to a compiled-in text tokenizer index, or [`UNSUPPORTED`].
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn text_tokenizer_for_model(ptr: *const u8, len: usize) -> i32 {
    let Ok(model) = core::str::from_utf8(bytes(ptr, len)) else {
        return UNSUPPORTED;
    };
    let Some(id) = ModelId::new(model) else {
        return UNSUPPORTED;
    };
    let Some(tok_id) = ModelResolver::<Text>::resolve(&BundledCatalog, id) else {
        return UNSUPPORTED;
    };
    match TextTokenizer::index_of(tok_id.as_str()) {
        Some(idx) => idx as i32,
        None => TEXT_UNCOMPILED,
    }
}

/// Resolves a model ID to a compiled-in image spec index, or [`UNSUPPORTED`].
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn image_spec_for_model(ptr: *const u8, len: usize) -> i32 {
    let Ok(model) = core::str::from_utf8(bytes(ptr, len)) else {
        return UNSUPPORTED;
    };
    let Some(id) = ModelId::new(model) else {
        return UNSUPPORTED;
    };
    let Some(spec_id) = ModelResolver::<Image>::resolve(&BundledCatalog, id) else {
        return UNSUPPORTED;
    };
    match ImageCounter::index_of(spec_id.as_str()) {
        Some(idx) => idx as i32,
        None => UNSUPPORTED,
    }
}

/// Resolves a model ID to a compiled-in audio spec index, or [`UNSUPPORTED`].
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn audio_spec_for_model(ptr: *const u8, len: usize) -> i32 {
    let Ok(model) = core::str::from_utf8(bytes(ptr, len)) else {
        return UNSUPPORTED;
    };
    let Some(id) = ModelId::new(model) else {
        return UNSUPPORTED;
    };
    let Some(spec_id) = ModelResolver::<Audio>::resolve(&BundledCatalog, id) else {
        return UNSUPPORTED;
    };
    match AudioCounter::index_of(spec_id.as_str()) {
        Some(idx) => idx as i32,
        None => UNSUPPORTED,
    }
}

/// Counts tokens for an image of `(width, height, detail_code)` using the image spec at `spec`.
/// `detail_code`: `0 = Auto`, `1 = Low`, `2 = High`.
/// Returns token count, or [`INVALID_DIMENSIONS`] / [`INVALID_DETAIL`].
#[no_mangle]
pub extern "C" fn count_image(spec: usize, width: f64, height: f64, detail_code: u32) -> i32 {
    let detail = match detail_code {
        0 => ImageDetail::Auto,
        1 => ImageDetail::Low,
        2 => ImageDetail::High,
        _ => return INVALID_DETAIL,
    };
    match binding::image_input_from_f64(width, height, detail) {
        Ok(input) => binding::js_count(ImageCounter::by_index(spec).unwrap().count(input)),
        Err(_) => INVALID_DIMENSIONS,
    }
}

/// Counts tokens for audio of `duration_ms` milliseconds using the audio spec at `spec`, or
/// returns [`INVALID_DURATION`].
#[no_mangle]
pub extern "C" fn count_audio(spec: usize, duration_ms: f64) -> i32 {
    match binding::audio_input_from_f64(duration_ms) {
        Ok(input) => binding::js_count(AudioCounter::by_index(spec).unwrap().count(input)),
        Err(_) => INVALID_DURATION,
    }
}

/// The most bytes of an image to pass to [`sniff_image`] at once.
#[no_mangle]
pub extern "C" fn sniff_window() -> usize {
    SNIFF_WINDOW
}

/// Sniffs the window of an image at `offset`, its next [`sniff_window`] bytes or all that remain.
/// Returns a format code (`0 = png`, `1 = jpeg`, `2 = webp`, `3 = gif`) with the width in `out_a`
/// and the height in `out_b`, [`SEEK`] with the next window's offset in `out_a`, or
/// [`INVALID_IMAGE`] / [`TRUNCATED`].
///
/// # Safety
///
/// `ptr` and `len` describe bytes in linear memory; `out_a` and `out_b` are writable pointers.
#[no_mangle]
pub unsafe extern "C" fn sniff_image(
    offset: usize,
    ptr: *const u8,
    len: usize,
    out_a: *mut u32,
    out_b: *mut u32,
) -> i32 {
    match sniff_step(offset, bytes(ptr, len)) {
        Ok(SniffStep::Done(dims)) => {
            *out_a = dims.width.get();
            *out_b = dims.height.get();
            match dims.format {
                ImageFormat::Png => 0,
                ImageFormat::Jpeg => 1,
                ImageFormat::Webp => 2,
                ImageFormat::Gif => 3,
            }
        }
        Ok(SniffStep::Seek(next)) => {
            // `usize` is 32 bits here.
            *out_a = next as u32;
            SEEK
        }
        Err(SniffError::Truncated) => TRUNCATED,
        Err(SniffError::UnknownFormat | SniffError::InvalidHeader) => INVALID_IMAGE,
    }
}

/// Estimated token count for text, or [`TOO_LONG`].
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn count_estimate(tokenizer: usize, ptr: *const u8, len: usize) -> i32 {
    match binding::count_estimate(tokenizer_at(tokenizer), bytes(ptr, len)) {
        // Estimates are capped at `i32::MAX`.
        Ok(tokens) => tokens as i32,
        Err(_) => TOO_LONG,
    }
}

/// Estimated input tokens of one nonempty user message, or [`TOO_LONG`] or [`EMPTY`].
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn estimate_single_user(model: usize, ptr: *const u8, len: usize) -> i32 {
    if len > i32::MAX as usize {
        return TOO_LONG;
    }
    match request_estimators()[model].try_estimate_bytes(bytes(ptr, len)) {
        Ok(tokens) => tokens as i32,
        Err(EstimateError::TextTooLong) => TOO_LONG,
        Err(EstimateError::EmptyMessage) => EMPTY,
    }
}

/// How many bytes a prefix checkpoint takes.
#[no_mangle]
pub extern "C" fn prefix_size() -> usize {
    size_of::<PrefixEstimate>()
}

/// Writes an empty checkpoint for a tokenizer to `state`.
///
/// # Safety
///
/// `state` points to [`prefix_size`] bytes the host owns, aligned to 16.
#[no_mangle]
pub unsafe extern "C" fn prefix_new(tokenizer: usize, state: *mut PrefixEstimate) {
    state.write(tokenizer_at(tokenizer).prefix());
}

/// Appends text to the checkpoint at `state`. Returns 0, or [`TOO_LONG`] with the checkpoint
/// unchanged.
///
/// # Safety
///
/// `state` holds a checkpoint this module wrote, and see [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn prefix_append(
    state: *mut PrefixEstimate,
    ptr: *const u8,
    len: usize,
) -> i32 {
    match binding::append(&mut *state, bytes(ptr, len)) {
        Ok(()) => 0,
        Err(_) => TOO_LONG,
    }
}

/// Estimated token count for all text appended to the checkpoint at `state`.
///
/// # Safety
///
/// `state` holds a checkpoint this module wrote.
#[no_mangle]
pub unsafe extern "C" fn prefix_estimate(state: *const PrefixEstimate) -> i32 {
    (*state).estimate() as i32
}
