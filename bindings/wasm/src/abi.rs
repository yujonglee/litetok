use stopdividingbyfour_runtime::{
    binding::{self, messages},
    request_models as models, sniff_step, Audio, AudioCounter, AudioFormat, BundledCatalog, Error,
    FramedItems, Framing, Image, ImageCounter, ImageDetail, ImageFormat, Item, JointEstimate,
    ModelId, ModelResolver, PrefixEstimate, RequestModel, SniffError, SniffStep, Text,
    TextTokenizer, ToolChoice, Video, VideoCounter, VideoResolution, SNIFF_WINDOW,
};

macro_rules! statuses {
    ($($(#[$doc:meta])* $name:ident = $code:literal => $message:expr,)*) => {
        /// What a function returns in place of a nonnegative result. The host reads this table
        /// through [`statuses`], so it is the only definition of a code, its name and its message.
        #[derive(Clone, Copy)]
        #[repr(i32)]
        enum Status {
            $($(#[$doc])* $name = $code,)*
        }

        const STATUSES: &[(&str, &str, &str)] =
            &[$((stringify!($code), stringify!($name), $message),)*];
        const _: () = { $(assert!($code < 0);)* };
    };
}

// An empty message marks a status the host handles by name.
statuses! {
    /// A text longer than `i32::MAX` bytes.
    TooLong = -1 => messages::TEXT_TOO_LONG,
    /// Model does not support the requested modality or is unknown.
    Unsupported = -3 => "",
    /// Image width or height was not an integer from 1 to `u32::MAX`.
    InvalidDimensions = -4 => messages::INVALID_IMAGE_SIDE,
    /// Audio duration was not a nonnegative safe integer.
    InvalidDuration = -5 => messages::INVALID_DURATION,
    /// Image format was not recognized.
    UnknownFormat = -6 => SniffError::UnknownFormat.message(),
    /// Image bytes ended before the dimensions.
    Truncated = -7 => SniffError::Truncated.message(),
    /// Image header was malformed.
    InvalidHeader = -8 => SniffError::InvalidHeader.message(),
    /// Model is recognized for text, but its tokenizer is not compiled into this build.
    TextUncompiled = -9 => "",
    /// Not an error: the image sniffer needs the window at another offset.
    Seek = -10 => "",
    InvalidAudio = -11 => messages::INVALID_AUDIO,
    InvalidVideoFps = -12 => messages::INVALID_VIDEO_FPS,
    InvalidVideoResolution = -13 => messages::INVALID_VIDEO_RESOLUTION,
    InvalidVideo = -14 => "",
}

impl From<SniffError> for Status {
    fn from(error: SniffError) -> Self {
        match error {
            SniffError::UnknownFormat => Self::UnknownFormat,
            SniffError::Truncated => Self::Truncated,
            SniffError::InvalidHeader => Self::InvalidHeader,
        }
    }
}

/// Where [`sniff_image`] leaves its results: three `u32`s, in this order.
#[repr(C)]
pub struct SniffResult {
    width: u32,
    height: u32,
    /// The next window's offset.
    next: u32,
}

/// Safe to write without a lock: the module has one thread, and no function calls the host.
static mut SNIFF_RESULT: SniffResult = SniffResult {
    width: 0,
    height: 0,
    next: 0,
};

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

/// Writes one `name family estimator` line per text tokenizer, in index order, and returns their length. If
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
        out.push(" ");
        out.push(tokenizer.estimator().as_str());
        out.push("\n");
    }
    out.len
}

/// Writes one `id measured-id` line per provider model, in index order, as [`tokenizers`] does. The
/// second ID is the model whose counts trained the estimator.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn request_models(ptr: *mut u8, cap: usize) -> usize {
    let mut out = Out { ptr, cap, len: 0 };
    for model in models() {
        out.push(model.id.as_str());
        out.push(" ");
        out.push(model.estimator.id.as_str());
        out.push("\n");
    }
    out.len
}

/// Whether a bundled request target still uses its measured framing.
#[no_mangle]
pub extern "C" fn matches_training(index: usize) -> bool {
    models()
        .get(index)
        .is_some_and(RequestModel::matches_training)
}

fn push_lines(ptr: *mut u8, cap: usize, lines: impl Iterator<Item = &'static str>) -> usize {
    let mut out = Out { ptr, cap, len: 0 };
    for line in lines {
        out.push(line);
        out.push("\n");
    }
    out.len
}

static mut ERROR_DETAIL: &str = "";

fn with_detail(status: Status, detail: &'static str) -> i32 {
    // SAFETY: as for SNIFF_RESULT, one thread and no calls back to the host.
    unsafe { ERROR_DETAIL = detail };
    status as i32
}

/// Writes the tokenizer ID for TextUncompiled or the reason for InvalidVideo.
/// Read immediately after either status, before another lookup or count.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn error_detail(ptr: *mut u8, cap: usize) -> usize {
    push_lines(ptr, cap, core::iter::once(ERROR_DETAIL))
}

/// Writes one `code name message` line per status, as [`tokenizers`] does.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn statuses(ptr: *mut u8, cap: usize) -> usize {
    let mut out = Out { ptr, cap, len: 0 };
    for (code, name, message) in STATUSES {
        for text in [code, " ", name, " ", message, "\n"] {
            out.push(text);
        }
    }
    out.len
}

/// Writes one image format per line, in the order of the codes [`sniff_image`] returns.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn image_formats(ptr: *mut u8, cap: usize) -> usize {
    push_lines(
        ptr,
        cap,
        ImageFormat::ALL.iter().copied().map(ImageFormat::as_str),
    )
}

/// Writes one image detail per line, in the order of the codes [`count_image`] takes.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn image_details(ptr: *mut u8, cap: usize) -> usize {
    push_lines(
        ptr,
        cap,
        ImageDetail::ALL.iter().copied().map(ImageDetail::as_str),
    )
}

/// Writes one resolution per line in the order of the codes [`count_video`] takes.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn video_resolutions(ptr: *mut u8, cap: usize) -> usize {
    push_lines(
        ptr,
        cap,
        VideoResolution::ALL
            .iter()
            .copied()
            .map(VideoResolution::as_str),
    )
}

/// Writes one image spec name per line, in index order.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn image_specs(ptr: *mut u8, cap: usize) -> usize {
    push_lines(ptr, cap, ImageCounter::all().map(|spec| spec.name()))
}

/// Writes one audio spec name per line, in index order.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn audio_specs(ptr: *mut u8, cap: usize) -> usize {
    push_lines(ptr, cap, AudioCounter::all().map(|spec| spec.name()))
}

/// Writes one video spec name per line, in index order.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn video_specs(ptr: *mut u8, cap: usize) -> usize {
    push_lines(ptr, cap, VideoCounter::all().map(|spec| spec.name()))
}

/// # Safety
///
/// See [`bytes`].
unsafe fn model_id<'a>(ptr: *const u8, len: usize) -> Option<ModelId<'a>> {
    ModelId::new(core::str::from_utf8(bytes(ptr, len)).ok()?)
}

fn index_or(index: Option<usize>, missing: Status) -> i32 {
    index.map_or(missing as i32, |i| i as i32)
}

/// Returns the tokenizer index with two low bits reserved for the fallback reason.
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn text_estimator_for_model(ptr: *const u8, len: usize) -> i32 {
    use stopdividingbyfour_runtime::TextFallback;
    let Some((index, fallback)) = model_id(ptr, len).and_then(binding::text_estimator_index) else {
        return Status::Unsupported as i32;
    };
    // Keep these two-bit codes in sync with fallbackReasons in glue.js.
    let reason = match fallback {
        None => 0,
        Some(TextFallback::NoEstimator) => 1,
        Some(TextFallback::UnknownModel) => 2,
    };
    ((index as i32) << 2) | reason
}

/// Resolves a model ID to a tokenizer index, [`Status::TextUncompiled`] or [`Status::Unsupported`].
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn text_tokenizer_for_model(ptr: *const u8, len: usize) -> i32 {
    let Some(id) = model_id(ptr, len) else {
        return Status::Unsupported as i32;
    };
    let Some(tok_id) = ModelResolver::<Text>::resolve(&BundledCatalog, id) else {
        return Status::Unsupported as i32;
    };
    match TextTokenizer::index_of(tok_id.as_str()) {
        Some(idx) => idx as i32,
        None => with_detail(Status::TextUncompiled, tok_id.as_str()),
    }
}

/// Resolves a model ID to a compiled-in image spec index, or [`Status::Unsupported`].
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn image_spec_for_model(ptr: *const u8, len: usize) -> i32 {
    let index = model_id(ptr, len)
        .and_then(|id| ModelResolver::<Image>::resolve(&BundledCatalog, id))
        .and_then(|spec| ImageCounter::index_of(spec.as_str()));
    index_or(index, Status::Unsupported)
}

/// Resolves a model ID to a compiled-in audio spec index, or [`Status::Unsupported`].
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn audio_spec_for_model(ptr: *const u8, len: usize) -> i32 {
    let index = model_id(ptr, len)
        .and_then(|id| ModelResolver::<Audio>::resolve(&BundledCatalog, id))
        .and_then(|spec| AudioCounter::index_of(spec.as_str()));
    index_or(index, Status::Unsupported)
}

/// Resolves a model ID to a compiled-in video spec index, or [`Status::Unsupported`].
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn video_spec_for_model(ptr: *const u8, len: usize) -> i32 {
    let index = model_id(ptr, len)
        .and_then(|id| ModelResolver::<Video>::resolve(&BundledCatalog, id))
        .and_then(|spec| VideoCounter::index_of(spec.as_str()));
    index_or(index, Status::Unsupported)
}

/// Counts tokens for an image using the image spec at `spec` and the detail at `detail` in
/// [`image_details`], or returns [`Status::InvalidDimensions`].
#[no_mangle]
pub extern "C" fn count_image(spec: usize, width: f64, height: f64, detail: usize) -> i32 {
    let detail = ImageDetail::ALL[detail];
    match binding::image_input_from_f64(width, height, detail) {
        Ok(input) => binding::js_count(ImageCounter::by_index(spec).unwrap().count(input)),
        Err(_) => Status::InvalidDimensions as i32,
    }
}

/// Counts tokens for audio of `duration_ms` milliseconds using the audio spec at `spec`, or
/// returns [`Status::InvalidDuration`].
#[no_mangle]
pub extern "C" fn count_audio(spec: usize, duration_ms: f64) -> i32 {
    match binding::audio_input_from_f64(duration_ms) {
        Ok(input) => binding::js_count(AudioCounter::by_index(spec).unwrap().count(input)),
        Err(_) => Status::InvalidDuration as i32,
    }
}

/// Duration in milliseconds of a complete MP3 or WAV clip, or [`Status::InvalidAudio`].
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn sniff_audio(mp3: bool, ptr: *const u8, len: usize) -> f64 {
    let format = if mp3 {
        AudioFormat::Mp3
    } else {
        AudioFormat::Wav
    };
    match format.duration_ms(bytes(ptr, len)) {
        Some(ms) => ms as f64,
        None => Status::InvalidAudio as i32 as f64,
    }
}

/// Estimates a static clip, using the same resolution codes as the C ABI.
#[no_mangle]
pub extern "C" fn count_video(
    spec: usize,
    duration_ms: f64,
    resolution: u8,
    fps: f64,
    include_audio: bool,
    width: u32,
    height: u32,
    source_frames: u32,
    sampled_frames: u32,
) -> i32 {
    let Some(counter) = VideoCounter::by_index(spec) else {
        return Status::Unsupported as i32;
    };
    let Ok(ms) = binding::duration_from_f64(duration_ms) else {
        return Status::InvalidDuration as i32;
    };
    let input = binding::video_input_from_codes(
        ms,
        resolution,
        fps,
        include_audio,
        width,
        height,
        source_frames,
        sampled_frames,
    );
    match input.and_then(|input| counter.count(input).map_err(Into::into)) {
        Ok(tokens) => binding::js_count(tokens),
        Err(binding::Error::InvalidVideoResolution) => Status::InvalidVideoResolution as i32,
        Err(binding::Error::InvalidVideoFps) => Status::InvalidVideoFps as i32,
        Err(binding::Error::Runtime(Error::InvalidVideo(reason))) => {
            with_detail(Status::InvalidVideo, reason)
        }
        Err(_) => unreachable!(),
    }
}

/// The most bytes of an image to pass to [`sniff_image`] at once.
#[no_mangle]
pub extern "C" fn sniff_window() -> usize {
    SNIFF_WINDOW
}

/// Where [`sniff_image`] leaves its results.
#[no_mangle]
pub extern "C" fn sniff_result() -> *const SniffResult {
    &raw const SNIFF_RESULT
}

/// Sniffs the window of an image at `offset`, its next [`sniff_window`] bytes or all that remain.
/// Returns the format's index in [`image_formats`] with `width` and `height` set in
/// [`sniff_result`], [`Status::Seek`] with `next` set, or the [`Status`] of a [`SniffError`].
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn sniff_image(offset: usize, ptr: *const u8, len: usize) -> i32 {
    let result = &raw mut SNIFF_RESULT;
    match sniff_step(offset, bytes(ptr, len)) {
        Ok(SniffStep::Done(dims)) => {
            (*result).width = dims.width.get();
            (*result).height = dims.height.get();
            dims.format as i32
        }
        Ok(SniffStep::Seek(next)) => {
            // `usize` is 32 bits here.
            (*result).next = next as u32;
            Status::Seek as i32
        }
        Err(error) => Status::from(error) as i32,
    }
}

/// Estimated token count for text, or [`Status::TooLong`].
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn count_estimate(tokenizer: usize, ptr: *const u8, len: usize) -> i32 {
    match binding::count_estimate(tokenizer_at(tokenizer), bytes(ptr, len)) {
        // Estimates are capped at `i32::MAX`.
        Ok(tokens) => tokens as i32,
        Err(_) => Status::TooLong as i32,
    }
}

struct Joint {
    model: &'static RequestModel<'static>,
    framing: Framing,
    texts: JointEstimate<'static>,
    items: FramedItems,
}

/// The request [`joint_add`] adds to. Safe without a lock for the same reason as [`SNIFF_RESULT`].
static mut JOINT: Option<Joint> = None;

fn joint() -> &'static mut Joint {
    let joint = &raw mut JOINT;
    // SAFETY: one thread, and no caller keeps the reference past its return.
    unsafe { (*joint).as_mut().unwrap() }
}

/// Starts a request whose texts the request model at `model` scores together.
#[no_mangle]
pub extern "C" fn joint_new(model: usize) {
    let model = &models()[model];
    let joint = &raw mut JOINT;
    // SAFETY: as in `joint`.
    unsafe {
        *joint = Some(Joint {
            model,
            framing: model.framing.0,
            texts: model.estimator.joint(),
            items: FramedItems::default(),
        });
    }
}

/// The framing of the request, which starts as the model's: the `u32` fields of [`Framing`] and then
/// of its `ToolFraming`, in order. The host writes a custom model's values there.
#[no_mangle]
pub extern "C" fn joint_framing() -> *mut Framing {
    &raw mut joint().framing
}

/// Records an item that adds framing: the system prompt, a message, a tool, a tool call, or a
/// serial, any or named tool choice, numbered from 0. `n` is whether a message has a name, or how
/// many inputs a call has.
#[no_mangle]
pub extern "C" fn joint_item(kind: usize, n: usize) {
    joint().items.see(match kind {
        0 => Item::System,
        1 => Item::Message {
            role: "",
            name: (n > 0).then_some(""),
        },
        2 => Item::Tool(""),
        3 => Item::ToolCall { inputs: n },
        4 => Item::ToolChoice(ToolChoice::Serial),
        5 => Item::ToolChoice(ToolChoice::Any),
        _ => Item::ToolChoice(ToolChoice::Tool),
    });
}

/// Adds one text to the request. Returns 0, or [`Status::TooLong`] with the request unchanged.
///
/// # Safety
///
/// See [`bytes`].
#[no_mangle]
pub unsafe extern "C" fn joint_add(ptr: *const u8, len: usize) -> i32 {
    match joint().texts.try_add_bytes(bytes(ptr, len)) {
        Ok(()) => 0,
        Err(_) => Status::TooLong as i32,
    }
}

/// Estimated tokens of the request's texts.
#[no_mangle]
pub extern "C" fn joint_text() -> i32 {
    let texts = &joint().texts;
    binding::js_count(texts.total().saturating_sub(texts.framing()))
}

/// Tokens the model adds around the texts.
#[no_mangle]
pub extern "C" fn joint_overhead() -> i32 {
    let joint = joint();
    let total = joint.texts.total();
    let text = total.saturating_sub(joint.texts.framing());
    let total = joint.model.reframe_as(&joint.framing, total, &joint.items);
    binding::js_count(total.saturating_sub(text))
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

/// Appends text to the checkpoint at `state`. Returns 0, or [`Status::TooLong`] with the checkpoint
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
        Err(_) => Status::TooLong as i32,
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
