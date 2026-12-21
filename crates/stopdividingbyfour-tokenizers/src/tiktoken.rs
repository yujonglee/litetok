//! Built-in `tiktoken-rs` BPE encoding lookup.

pub use tiktoken_rs::CoreBPE;

/// Looks up a built-in `tiktoken-rs` BPE encoding by name.
pub fn encoding(name: &str) -> Option<&'static CoreBPE> {
    match name {
        "cl100k_base" => Some(tiktoken_rs::cl100k_base_singleton()),
        "o200k_base" => Some(tiktoken_rs::o200k_base_singleton()),
        "o200k_harmony" => Some(tiktoken_rs::o200k_harmony_singleton()),
        "p50k_base" => Some(tiktoken_rs::p50k_base_singleton()),
        "p50k_edit" => Some(tiktoken_rs::p50k_edit_singleton()),
        "r50k_base" | "gpt2" => Some(tiktoken_rs::r50k_base_singleton()),
        _ => None,
    }
}
