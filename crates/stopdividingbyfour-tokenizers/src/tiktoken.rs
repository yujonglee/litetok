//! Built-in `tiktoken-rs` BPE encodings.

use std::str::FromStr;

use strum::{AsRefStr, EnumString, IntoStaticStr, VariantArray};
pub use tiktoken_rs::CoreBPE;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, AsRefStr, EnumString, IntoStaticStr, VariantArray,
)]
#[strum(serialize_all = "snake_case")]
pub enum Encoding {
    Cl100kBase,
    O200kBase,
    O200kHarmony,
    P50kBase,
    P50kEdit,
    #[strum(serialize = "r50k_base", serialize = "gpt2")]
    R50kBase,
}

impl Encoding {
    pub fn bpe(self) -> &'static CoreBPE {
        match self {
            Self::Cl100kBase => tiktoken_rs::cl100k_base_singleton(),
            Self::O200kBase => tiktoken_rs::o200k_base_singleton(),
            Self::O200kHarmony => tiktoken_rs::o200k_harmony_singleton(),
            Self::P50kBase => tiktoken_rs::p50k_base_singleton(),
            Self::P50kEdit => tiktoken_rs::p50k_edit_singleton(),
            Self::R50kBase => tiktoken_rs::r50k_base_singleton(),
        }
    }
}

/// Looks up a built-in `tiktoken-rs` BPE encoding by name.
pub fn encoding(name: &str) -> Option<&'static CoreBPE> {
    Encoding::from_str(name).ok().map(Encoding::bpe)
}
