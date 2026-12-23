use stopdividingbyfour_runtime::{
    binding, AudioCounter, ImageCounter, ImageDetail, VideoCounter, VideoInput, VideoResolution,
};

use crate::status::{map_error, slice_from_raw, StopDividingByFourStatus};

/// Image detail mode for C ABI image token counting.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopDividingByFourImageDetail {
    Auto = 0,
    Low = 1,
    High = 2,
}

/// Per-frame resolution for C ABI video token counting.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopDividingByFourVideoResolution {
    Default = 0,
    Low = 1,
    Medium = 2,
    High = 3,
}

// cbindgen needs literal discriminants. Keep them aligned with the core codes.
const _: () = {
    assert!(StopDividingByFourImageDetail::Auto as u8 == ImageDetail::Auto.as_u8());
    assert!(StopDividingByFourImageDetail::Low as u8 == ImageDetail::Low.as_u8());
    assert!(StopDividingByFourImageDetail::High as u8 == ImageDetail::High.as_u8());
    assert!(StopDividingByFourVideoResolution::Default as u8 == VideoResolution::Default as u8);
    assert!(StopDividingByFourVideoResolution::Low as u8 == VideoResolution::Low as u8);
    assert!(StopDividingByFourVideoResolution::Medium as u8 == VideoResolution::Medium as u8);
    assert!(StopDividingByFourVideoResolution::High as u8 == VideoResolution::High as u8);
};

impl From<StopDividingByFourImageDetail> for ImageDetail {
    #[inline]
    fn from(value: StopDividingByFourImageDetail) -> Self {
        match value {
            StopDividingByFourImageDetail::Auto => ImageDetail::Auto,
            StopDividingByFourImageDetail::Low => ImageDetail::Low,
            StopDividingByFourImageDetail::High => ImageDetail::High,
        }
    }
}

/// Number of compiled-in image specs. Valid indices are `0..stopdividingbyfour_image_spec_count()`.
#[no_mangle]
pub extern "C" fn stopdividingbyfour_image_spec_count() -> usize {
    ImageCounter::all().len()
}

/// Looks up an image spec by registry name and writes its index to `out_index`.
///
/// # Safety
///
/// - `name` must be valid for `name_len` bytes when `name_len > 0`.
/// - `out_index` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_image_spec_find(
    name: *const u8,
    name_len: usize,
    out_index: *mut usize,
) -> StopDividingByFourStatus {
    if out_index.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let bytes = match slice_from_raw(name, name_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let Ok(name_str) = core::str::from_utf8(bytes) else {
        return StopDividingByFourStatus::UnknownImageSpec;
    };
    match ImageCounter::index_of(name_str) {
        Some(index) => {
            *out_index = index;
            StopDividingByFourStatus::Ok
        }
        None => StopDividingByFourStatus::UnknownImageSpec,
    }
}

/// Resolves an image spec index for a provider model ID.
///
/// # Safety
///
/// - `model` must be valid for `model_len` bytes when `model_len > 0`.
/// - `out_index` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_image_spec_find_for_model(
    model: *const u8,
    model_len: usize,
    out_index: *mut usize,
) -> StopDividingByFourStatus {
    if out_index.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let bytes = match slice_from_raw(model, model_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let Ok(model_str) = core::str::from_utf8(bytes) else {
        return StopDividingByFourStatus::UnsupportedModality;
    };
    match ImageCounter::from_model(model_str).and_then(|c| {
        ImageCounter::index_of(c.name()).ok_or_else(|| {
            stopdividingbyfour_runtime::Error::UnknownImageSpec {
                name: c.name().into(),
            }
        })
    }) {
        Ok(index) => {
            *out_index = index;
            StopDividingByFourStatus::Ok
        }
        Err(err) => map_error(binding::Error::Runtime(err)),
    }
}

/// Writes a static UTF-8 slice `(out_ptr, out_len)` for the image spec name at `index`.
///
/// # Safety
///
/// `out_ptr` and `out_len` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_image_spec_name(
    index: usize,
    out_ptr: *mut *const u8,
    out_len: *mut usize,
) -> StopDividingByFourStatus {
    if out_ptr.is_null() || out_len.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(counter) = ImageCounter::by_index(index) else {
        return StopDividingByFourStatus::UnknownImageSpec;
    };
    let name = counter.name();
    *out_ptr = name.as_ptr();
    *out_len = name.len();
    StopDividingByFourStatus::Ok
}

/// Counts tokens for an image of `(width, height, detail)` using the image spec at `spec_index`.
///
/// `detail` must be one of the [`StopDividingByFourImageDetail`] discriminants
/// (`0 = Auto`, `1 = Low`, `2 = High`); any other value returns
/// [`StopDividingByFourStatus::InvalidDetail`].
///
/// # Safety
///
/// `out_tokens` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_image_count(
    spec_index: usize,
    width: u32,
    height: u32,
    detail: u8,
    out_tokens: *mut usize,
) -> StopDividingByFourStatus {
    if out_tokens.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(detail) = ImageDetail::from_u8(detail) else {
        return StopDividingByFourStatus::InvalidDetail;
    };
    let Some(counter) = ImageCounter::by_index(spec_index) else {
        return StopDividingByFourStatus::UnknownImageSpec;
    };
    match binding::count_image(counter, width, height, detail) {
        Ok(tokens) => {
            *out_tokens = tokens;
            StopDividingByFourStatus::Ok
        }
        Err(err) => map_error(err),
    }
}

/// Number of compiled-in audio specs. Valid indices are `0..stopdividingbyfour_audio_spec_count()`.
#[no_mangle]
pub extern "C" fn stopdividingbyfour_audio_spec_count() -> usize {
    AudioCounter::all().len()
}

/// Looks up an audio spec by registry name and writes its index to `out_index`.
///
/// # Safety
///
/// - `name` must be valid for `name_len` bytes when `name_len > 0`.
/// - `out_index` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_audio_spec_find(
    name: *const u8,
    name_len: usize,
    out_index: *mut usize,
) -> StopDividingByFourStatus {
    if out_index.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let bytes = match slice_from_raw(name, name_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let Ok(name_str) = core::str::from_utf8(bytes) else {
        return StopDividingByFourStatus::UnknownAudioSpec;
    };
    match AudioCounter::index_of(name_str) {
        Some(index) => {
            *out_index = index;
            StopDividingByFourStatus::Ok
        }
        None => StopDividingByFourStatus::UnknownAudioSpec,
    }
}

/// Resolves an audio spec index for a provider model ID.
///
/// # Safety
///
/// - `model` must be valid for `model_len` bytes when `model_len > 0`.
/// - `out_index` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_audio_spec_find_for_model(
    model: *const u8,
    model_len: usize,
    out_index: *mut usize,
) -> StopDividingByFourStatus {
    if out_index.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let bytes = match slice_from_raw(model, model_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let Ok(model_str) = core::str::from_utf8(bytes) else {
        return StopDividingByFourStatus::UnsupportedModality;
    };
    match AudioCounter::from_model(model_str).and_then(|c| {
        AudioCounter::index_of(c.name()).ok_or_else(|| {
            stopdividingbyfour_runtime::Error::UnknownAudioSpec {
                name: c.name().into(),
            }
        })
    }) {
        Ok(index) => {
            *out_index = index;
            StopDividingByFourStatus::Ok
        }
        Err(err) => map_error(binding::Error::Runtime(err)),
    }
}

/// Writes a static UTF-8 slice `(out_ptr, out_len)` for the audio spec name at `index`.
///
/// # Safety
///
/// `out_ptr` and `out_len` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_audio_spec_name(
    index: usize,
    out_ptr: *mut *const u8,
    out_len: *mut usize,
) -> StopDividingByFourStatus {
    if out_ptr.is_null() || out_len.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(counter) = AudioCounter::by_index(index) else {
        return StopDividingByFourStatus::UnknownAudioSpec;
    };
    let name = counter.name();
    *out_ptr = name.as_ptr();
    *out_len = name.len();
    StopDividingByFourStatus::Ok
}

/// Counts tokens for audio of `duration_ms` milliseconds using the audio spec at `spec_index`.
///
/// # Safety
///
/// `out_tokens` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_audio_count(
    spec_index: usize,
    duration_ms: u64,
    out_tokens: *mut usize,
) -> StopDividingByFourStatus {
    if out_tokens.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(counter) = AudioCounter::by_index(spec_index) else {
        return StopDividingByFourStatus::UnknownAudioSpec;
    };
    *out_tokens = binding::count_audio(counter, duration_ms);
    StopDividingByFourStatus::Ok
}

/// Number of compiled-in video specs. Valid indices are `0..stopdividingbyfour_video_spec_count()`.
#[no_mangle]
pub extern "C" fn stopdividingbyfour_video_spec_count() -> usize {
    VideoCounter::all().len()
}

/// Looks up a video spec by registry name and writes its index to `out_index`.
///
/// # Safety
///
/// - `name` must be valid for `name_len` bytes when `name_len > 0`.
/// - `out_index` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_video_spec_find(
    name: *const u8,
    name_len: usize,
    out_index: *mut usize,
) -> StopDividingByFourStatus {
    if out_index.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let bytes = match slice_from_raw(name, name_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let Ok(name_str) = core::str::from_utf8(bytes) else {
        return StopDividingByFourStatus::UnknownVideoSpec;
    };
    match VideoCounter::index_of(name_str) {
        Some(index) => {
            *out_index = index;
            StopDividingByFourStatus::Ok
        }
        None => StopDividingByFourStatus::UnknownVideoSpec,
    }
}

/// Resolves a video spec index for a provider model ID.
///
/// # Safety
///
/// - `model` must be valid for `model_len` bytes when `model_len > 0`.
/// - `out_index` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_video_spec_find_for_model(
    model: *const u8,
    model_len: usize,
    out_index: *mut usize,
) -> StopDividingByFourStatus {
    if out_index.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let bytes = match slice_from_raw(model, model_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let Ok(model_str) = core::str::from_utf8(bytes) else {
        return StopDividingByFourStatus::UnsupportedModality;
    };
    match VideoCounter::from_model(model_str).and_then(|c| {
        VideoCounter::index_of(c.name()).ok_or_else(|| {
            stopdividingbyfour_runtime::Error::UnknownVideoSpec {
                name: c.name().into(),
            }
        })
    }) {
        Ok(index) => {
            *out_index = index;
            StopDividingByFourStatus::Ok
        }
        Err(err) => map_error(binding::Error::Runtime(err)),
    }
}

/// Writes a static UTF-8 slice `(out_ptr, out_len)` for the video spec name at `index`.
///
/// # Safety
///
/// `out_ptr` and `out_len` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_video_spec_name(
    index: usize,
    out_ptr: *mut *const u8,
    out_len: *mut usize,
) -> StopDividingByFourStatus {
    if out_ptr.is_null() || out_len.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(counter) = VideoCounter::by_index(index) else {
        return StopDividingByFourStatus::UnknownVideoSpec;
    };
    let name = counter.name();
    *out_ptr = name.as_ptr();
    *out_len = name.len();
    StopDividingByFourStatus::Ok
}

/// Estimates video tokens for the clipped duration in milliseconds.
/// Use a `StopDividingByFourVideoResolution` code for `resolution`. Pass 0 for
/// `fps` to use the model default. Models that support a fixed rate accept
/// a subset of 0.001 to 24 FPS in steps of 0.001. For models that require
/// dimensions or frame counts, use `stopdividingbyfour_video_count_with_metadata`.
///
/// # Safety
///
/// `out_tokens` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_video_count(
    spec_index: usize,
    duration_ms: u64,
    resolution: u8,
    fps: f64,
    include_audio: bool,
    out_tokens: *mut usize,
) -> StopDividingByFourStatus {
    stopdividingbyfour_video_count_with_metadata(
        spec_index,
        duration_ms,
        resolution,
        fps,
        include_audio,
        0,
        0,
        0,
        0,
        out_tokens,
    )
}

/// Estimates a clip with optional frame metadata. Use a `StopDividingByFourVideoResolution`
/// code for `resolution` and pass 0 for `fps` to use the model default.
/// Zero omits a dimension or frame count. Supply both dimensions together.
///
/// # Safety
///
/// `out_tokens` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_video_count_with_metadata(
    spec_index: usize,
    duration_ms: u64,
    resolution: u8,
    fps: f64,
    include_audio: bool,
    width: u32,
    height: u32,
    source_frames: u32,
    sampled_frames: u32,
    out_tokens: *mut usize,
) -> StopDividingByFourStatus {
    if out_tokens.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(counter) = VideoCounter::by_index(spec_index) else {
        return StopDividingByFourStatus::UnknownVideoSpec;
    };
    let Some(resolution) = VideoResolution::from_u8(resolution) else {
        return StopDividingByFourStatus::InvalidVideo;
    };
    let mut input = VideoInput::from_ms(duration_ms)
        .with_resolution(resolution)
        .with_audio(include_audio);
    if fps != 0.0 {
        let Some(updated) = input.with_fps(fps) else {
            return StopDividingByFourStatus::InvalidVideo;
        };
        input = updated;
    }
    let field = |n| (n != 0).then_some(n);
    let Ok(input) = binding::video_metadata(
        input,
        field(width),
        field(height),
        field(source_frames),
        field(sampled_frames),
    ) else {
        return StopDividingByFourStatus::InvalidVideo;
    };
    let Ok(tokens) = counter.count(input) else {
        return StopDividingByFourStatus::InvalidVideo;
    };
    *out_tokens = tokens;
    StopDividingByFourStatus::Ok
}

/// Sniffs `(width, height)` from PNG, JPEG, WebP, or GIF header bytes.
///
/// # Safety
///
/// - `bytes` must be valid for `bytes_len` bytes when `bytes_len > 0`.
/// - `out_width` and `out_height` must be non-null and writable.
#[cfg(feature = "sniff")]
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_image_dimensions(
    bytes: *const u8,
    bytes_len: usize,
    out_width: *mut u32,
    out_height: *mut u32,
) -> StopDividingByFourStatus {
    if out_width.is_null() || out_height.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let slice = match slice_from_raw(bytes, bytes_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    match binding::image_dimensions(slice) {
        Ok(dims) => {
            *out_width = dims.width.get();
            *out_height = dims.height.get();
            StopDividingByFourStatus::Ok
        }
        Err(err) => map_error(err),
    }
}
