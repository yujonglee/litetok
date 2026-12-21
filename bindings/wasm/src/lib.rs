//! The WebAssembly module behind the `stopdividingbyfour` npm package's `stopdividingbyfour/wasm` entry: a C ABI over
//! `stopdividingbyfour-runtime`, called by `bindings/node/glue.js`.
//!
//! The module is built without `std`, an allocator or a panic message, which is most of what a
//! small Rust module otherwise carries. So the host owns the memory: it grows it, writes UTF-8
//! there and passes a pointer and a length. A tokenizer or request model is its index in the
//! sorted list, which the host reads once and searches itself. A function that can fail returns
//! a negative code and the host supplies the message, the same text as
//! `stopdividingbyfour_runtime::binding::Error`.

#![cfg_attr(target_arch = "wasm32", no_std)]

use stopdividingbyfour_runtime::{
    binding, request_estimators, EstimateError, PrefixEstimate, Tokenizer,
};

/// A text longer than `i32::MAX` bytes.
const TOO_LONG: i32 = -1;
/// A single-user-message estimate asked for empty text.
const EMPTY: i32 = -2;

// The host keeps a checkpoint as its bytes, at the start of memory it grew, and copies them back
// in before each call.
const _: () = assert!(align_of::<PrefixEstimate>() <= 16);
const _: () = assert!(!core::mem::needs_drop::<PrefixEstimate>());

/// A panic is a bug in this module or a host that broke a function's contract. Either way the
/// module traps, and no message is formatted.
#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

/// Nothing this module calls allocates, but the runtime links `alloc` for the APIs that do.
#[cfg(target_arch = "wasm32")]
mod heap {
    use core::alloc::{GlobalAlloc, Layout};

    struct NoHeap;

    // SAFETY: a null return reports failure, and nothing was allocated to free.
    unsafe impl GlobalAlloc for NoHeap {
        unsafe fn alloc(&self, _: Layout) -> *mut u8 {
            core::ptr::null_mut()
        }

        unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
    }

    #[global_allocator]
    static HEAP: NoHeap = NoHeap;
}

/// Text to count. It need not be valid UTF-8.
///
/// # Safety
///
/// `ptr` and `len` describe bytes the host wrote into the module's memory.
unsafe fn text<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    core::slice::from_raw_parts(ptr, len)
}

fn tokenizer_at(index: usize) -> Tokenizer {
    Tokenizer::by_index(index).unwrap()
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

/// Writes one `name family` line per tokenizer, in index order, and returns their length. If
/// that is more than `cap`, the host calls again with a buffer that long.
///
/// # Safety
///
/// The host owns `cap` bytes at `ptr`.
#[no_mangle]
pub unsafe extern "C" fn tokenizers(ptr: *mut u8, cap: usize) -> usize {
    let mut out = Out { ptr, cap, len: 0 };
    for tokenizer in Tokenizer::all() {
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

/// Estimated token count for text, or [`TOO_LONG`].
///
/// # Safety
///
/// See [`text`].
#[no_mangle]
pub unsafe extern "C" fn count_estimate(tokenizer: usize, ptr: *const u8, len: usize) -> i32 {
    match binding::count_estimate(tokenizer_at(tokenizer), text(ptr, len)) {
        // Estimates are capped at `i32::MAX`.
        Ok(tokens) => tokens as i32,
        Err(_) => TOO_LONG,
    }
}

/// Estimated input tokens of one nonempty user message, or [`TOO_LONG`] or [`EMPTY`].
///
/// # Safety
///
/// See [`text`].
#[no_mangle]
pub unsafe extern "C" fn estimate_single_user(model: usize, ptr: *const u8, len: usize) -> i32 {
    if len > i32::MAX as usize {
        return TOO_LONG;
    }
    match request_estimators()[model].try_estimate_bytes(text(ptr, len)) {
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
/// `state` holds a checkpoint this module wrote, and see [`text`].
#[no_mangle]
pub unsafe extern "C" fn prefix_append(
    state: *mut PrefixEstimate,
    ptr: *const u8,
    len: usize,
) -> i32 {
    match binding::append(&mut *state, text(ptr, len)) {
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
