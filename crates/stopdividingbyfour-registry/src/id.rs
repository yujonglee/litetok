use core::fmt;

const fn is_safe_stem(name: &str) -> bool {
    let bytes = name.as_bytes();
    if matches!(bytes, b"" | b"." | b"..") {
        return false;
    }
    let mut i = 0;
    while i < bytes.len() {
        if !matches!(bytes[i], b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.') {
            return false;
        }
        i += 1;
    }
    true
}

const fn is_whitespace_or_control(code: u32) -> bool {
    matches!(
        code,
        0x0000..=0x0020
            | 0x007F..=0x00A0
            | 0x1680
            | 0x2000..=0x200A
            | 0x2028
            | 0x2029
            | 0x202F
            | 0x205F
            | 0x3000
    )
}

const fn is_valid_model_id(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i];
        let (code, step) = if b0 < 0x80 {
            (b0 as u32, 1)
        } else if b0 < 0xE0 {
            (
                (((b0 & 0x1F) as u32) << 6) | ((bytes[i + 1] & 0x3F) as u32),
                2,
            )
        } else if b0 < 0xF0 {
            (
                (((b0 & 0x0F) as u32) << 12)
                    | (((bytes[i + 1] & 0x3F) as u32) << 6)
                    | ((bytes[i + 2] & 0x3F) as u32),
                3,
            )
        } else {
            (
                (((b0 & 0x07) as u32) << 18)
                    | (((bytes[i + 1] & 0x3F) as u32) << 12)
                    | (((bytes[i + 2] & 0x3F) as u32) << 6)
                    | ((bytes[i + 3] & 0x3F) as u32),
                4,
            )
        };
        if is_whitespace_or_control(code) {
            return false;
        }
        i += step;
    }
    true
}

/// A provider or checkpoint model identifier, such as `"gpt-4o"` or `"Qwen/Qwen3-8B"`.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ModelId<'a>(pub(crate) &'a str);

impl<'a> ModelId<'a> {
    /// Accepts a non-empty, case-sensitive identifier with no whitespace or control characters.
    pub const fn new(name: &'a str) -> Option<Self> {
        if is_valid_model_id(name) {
            Some(Self(name))
        } else {
            None
        }
    }

    /// The model identifier.
    pub const fn as_str(self) -> &'a str {
        self.0
    }
}

impl fmt::Display for ModelId<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// A tokenizer name, independent of whether a model has been trained for it.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TokenizerId<'a>(pub(crate) &'a str);

impl<'a> TokenizerId<'a> {
    /// Accepts a name of lowercase letters, digits, `_`, `-` and `.`, other than `.` and `..`.
    /// A valid name is not necessarily registered.
    pub const fn new(name: &'a str) -> Option<Self> {
        if is_safe_stem(name) {
            Some(Self(name))
        } else {
            None
        }
    }

    /// The name.
    pub const fn as_str(self) -> &'a str {
        self.0
    }
}

impl fmt::Display for TokenizerId<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// An estimator name, identifying a trained weight set under `tokenizers/<name>/`.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct EstimatorId<'a>(pub(crate) &'a str);

impl<'a> EstimatorId<'a> {
    /// Accepts a name of lowercase letters, digits, `_`, `-` and `.`, other than `.` and `..`.
    pub const fn new(name: &'a str) -> Option<Self> {
        if is_safe_stem(name) {
            Some(Self(name))
        } else {
            None
        }
    }

    /// The estimator name.
    pub const fn as_str(self) -> &'a str {
        self.0
    }
}

impl fmt::Display for EstimatorId<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// An image token-counting specification name, such as `"openai-tile-85-170"`.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ImageSpecId<'a>(pub(crate) &'a str);

impl<'a> ImageSpecId<'a> {
    /// Accepts a name of lowercase letters, digits, `_`, `-` and `.`, other than `.` and `..`.
    pub const fn new(name: &'a str) -> Option<Self> {
        if is_safe_stem(name) {
            Some(Self(name))
        } else {
            None
        }
    }

    /// The image spec name.
    pub const fn as_str(self) -> &'a str {
        self.0
    }
}

impl fmt::Display for ImageSpecId<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// An audio token-counting specification name, such as `"gemini-audio-32tps"`.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AudioSpecId<'a>(pub(crate) &'a str);

impl<'a> AudioSpecId<'a> {
    /// Accepts a name of lowercase letters, digits, `_`, `-` and `.`, other than `.` and `..`.
    pub const fn new(name: &'a str) -> Option<Self> {
        if is_safe_stem(name) {
            Some(Self(name))
        } else {
            None
        }
    }

    /// The audio spec name.
    pub const fn as_str(self) -> &'a str {
        self.0
    }
}

impl fmt::Display for AudioSpecId<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// A video token-counting specification name, such as `"gemini-video-2"`.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct VideoSpecId<'a>(pub(crate) &'a str);

impl<'a> VideoSpecId<'a> {
    /// Accepts a name of lowercase letters, digits, `_`, `-` and `.`, other than `.` and `..`.
    pub const fn new(name: &'a str) -> Option<Self> {
        if is_safe_stem(name) {
            Some(Self(name))
        } else {
            None
        }
    }

    /// The video spec name.
    pub const fn as_str(self) -> &'a str {
        self.0
    }
}

impl fmt::Display for VideoSpecId<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// Input modality supported by a model.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Modality {
    /// Plain text tokens.
    Text,
    /// Image tokens.
    Image,
    /// Audio tokens.
    Audio,
    /// Static video tokens.
    Video,
}

impl Modality {
    /// Lowercase identifier for this modality.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Image => "image",
            Self::Audio => "audio",
            Self::Video => "video",
        }
    }
}

impl fmt::Display for Modality {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn id_accepts_safe_filename_stem() {
        assert_eq!(TokenizerId::new("v2.a-b_c").unwrap().as_str(), "v2.a-b_c");
        assert_eq!(EstimatorId::new("v2.a-b_c").unwrap().as_str(), "v2.a-b_c");
    }

    #[rstest]
    fn id_rejects_unsafe_filename_stems(
        #[values("", ".", "..", "../new", "x/y", "A", "a b")] invalid: &str,
    ) {
        assert!(TokenizerId::new(invalid).is_none());
        assert!(EstimatorId::new(invalid).is_none());
    }

    #[rstest]
    fn model_id_accepts_valid_ids(
        #[values(
            "gpt-4o",
            "Qwen/Qwen3-8B",
            "claude-sonnet-5-5",
            "v1.2_beta:latest",
            "модель"
        )]
        valid: &str,
    ) {
        assert_eq!(ModelId::new(valid).unwrap().as_str(), valid);
    }

    #[rstest]
    fn model_id_is_case_sensitive() {
        assert_ne!(
            ModelId::new("GPT-4o").unwrap(),
            ModelId::new("gpt-4o").unwrap()
        );
    }

    #[rstest]
    fn model_id_rejects_empty_whitespace_and_control_chars(
        #[values(
            "",
            " ",
            "gpt 4o",
            "gpt-4o\n",
            "gpt-4o\t",
            "gpt-4o\0",
            "gpt-4o\u{007f}",
            "gpt-4o\u{00a0}",
            "gpt-4o\u{3000}"
        )]
        invalid: &str,
    ) {
        assert!(
            ModelId::new(invalid).is_none(),
            "expected rejection: {invalid:?}"
        );
    }

    #[rstest]
    fn const_whitespace_and_control_matches_char_methods() {
        for code in 0..=0x10_FFFFu32 {
            if let Some(c) = char::from_u32(code) {
                assert_eq!(
                    is_whitespace_or_control(code),
                    c.is_whitespace() || c.is_control(),
                    "mismatch at U+{code:04X}"
                );
            }
        }
    }
}
