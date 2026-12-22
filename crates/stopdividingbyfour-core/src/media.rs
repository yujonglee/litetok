//! Deterministic analytical token counters for non-text modalities (images and audio).

use core::fmt;
use core::str::FromStr;

use stopdividingbyfour_registry::{AudioFormula, AudioSpecId, ImageFormula, ImageSpecId};

/// Image detail level requested from the provider.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum ImageDetail {
    /// Let the provider choose (for pricing, treated as high detail where applicable).
    #[default]
    Auto,
    /// Low-resolution preview mode.
    Low,
    /// Full tiled/patched high-resolution mode.
    High,
}

impl ImageDetail {
    /// Lowercase name (`"auto"`, `"low"`, `"high"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Low => "low",
            Self::High => "high",
        }
    }

    /// Parses a compact integer code (`0 = auto`, `1 = low`, `2 = high`) used across FFI/WASM.
    pub const fn from_u8(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Auto),
            1 => Some(Self::Low),
            2 => Some(Self::High),
            _ => None,
        }
    }

    /// Compact integer code (`0 = auto`, `1 = low`, `2 = high`).
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Auto => 0,
            Self::Low => 1,
            Self::High => 2,
        }
    }
}

impl fmt::Display for ImageDetail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Invalid [`ImageDetail`] string.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParseImageDetailError;

impl fmt::Display for ParseImageDetailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid image detail; expected \"auto\", \"low\", or \"high\"")
    }
}

impl core::error::Error for ParseImageDetailError {}

impl FromStr for ImageDetail {
    type Err = ParseImageDetailError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "auto" => Ok(Self::Auto),
            "low" => Ok(Self::Low),
            "high" => Ok(Self::High),
            _ => Err(ParseImageDetailError),
        }
    }
}

/// Scalar dimensions and detail level of an image to count.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ImageInput {
    /// Width in pixels (must be > 0).
    pub width: u32,
    /// Height in pixels (must be > 0).
    pub height: u32,
    /// Detail level.
    pub detail: ImageDetail,
}

impl ImageInput {
    /// Creates an image input with [`ImageDetail::Auto`].
    #[inline]
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            detail: ImageDetail::Auto,
        }
    }

    /// Sets the detail level.
    #[inline]
    pub const fn with_detail(mut self, detail: ImageDetail) -> Self {
        self.detail = detail;
        self
    }
}

/// Scalar duration of an audio clip to count.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct AudioInput {
    /// Duration in milliseconds.
    pub duration_ms: u64,
}

impl AudioInput {
    /// Creates an audio input from a duration in milliseconds.
    #[inline]
    pub const fn from_ms(duration_ms: u64) -> Self {
        Self { duration_ms }
    }

    /// Creates an audio input from whole seconds.
    #[inline]
    pub const fn from_secs(secs: u64) -> Self {
        Self {
            duration_ms: secs.saturating_mul(1000),
        }
    }
}

/// Why a media token count failed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MediaError {
    /// Width or height was zero.
    InvalidDimensions { width: u32, height: u32 },
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidDimensions { width, height } => {
                write!(f, "image dimensions must be positive, got {width}x{height}")
            }
        }
    }
}

impl core::error::Error for MediaError {}

/// A named image token-counting specification.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ImageSpec<'a> {
    /// Specification ID, such as `"openai-tile-85-170"`.
    pub id: ImageSpecId<'a>,
    /// Analytical formula.
    pub formula: ImageFormula,
}

impl ImageSpec<'_> {
    /// Computes the token count for `input`.
    #[inline]
    pub fn count(&self, input: ImageInput) -> Result<usize, MediaError> {
        count_image_formula(self.formula, input)
    }
}

/// A named audio token-counting specification.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct AudioSpec<'a> {
    /// Specification ID, such as `"gemini-audio-32tps"`.
    pub id: AudioSpecId<'a>,
    /// Analytical formula.
    pub formula: AudioFormula,
}

impl AudioSpec<'_> {
    /// Computes the token count for `input`.
    #[inline]
    pub fn count(&self, input: AudioInput) -> usize {
        count_audio_formula(self.formula, input)
    }
}

/// Evaluates an [`ImageFormula`] on `input` using deterministic `no_std` integer arithmetic.
pub fn count_image_formula(formula: ImageFormula, input: ImageInput) -> Result<usize, MediaError> {
    if input.width == 0 || input.height == 0 {
        return Err(MediaError::InvalidDimensions {
            width: input.width,
            height: input.height,
        });
    }

    let tokens: u64 = match formula {
        ImageFormula::OpenAiTile {
            low_tokens,
            base_tokens,
            tile_tokens,
            max_dim,
            short_side,
            tile_size,
        } => {
            if input.detail == ImageDetail::Low {
                u64::from(low_tokens)
            } else {
                let (mut w, mut h) = (u64::from(input.width), u64::from(input.height));
                let max_dim = u64::from(max_dim);
                let short_side = u64::from(short_side);
                let tile_size = u64::from(tile_size);

                let long = w.max(h);
                if long > max_dim {
                    w = (w * max_dim / long).max(1);
                    h = (h * max_dim / long).max(1);
                }
                let short = w.min(h);
                if short > short_side {
                    w = (w * short_side / short).max(1);
                    h = (h * short_side / short).max(1);
                }
                let tiles = w.div_ceil(tile_size) * h.div_ceil(tile_size);
                u64::from(base_tokens) + tiles * u64::from(tile_tokens)
            }
        }
        ImageFormula::Patch {
            patch_size,
            max_patches,
            multiplier_num,
            multiplier_den,
            overhead,
            low_tokens,
        } => {
            if input.detail == ImageDetail::Low {
                if let Some(low) = low_tokens {
                    return Ok(low as usize);
                }
            }
            let w = u64::from(input.width);
            let h = u64::from(input.height);
            let ps = u64::from(patch_size);
            let max_p = u64::from(max_patches);

            let raw_patches = w.div_ceil(ps).saturating_mul(h.div_ceil(ps));
            let patches = if raw_patches <= max_p {
                raw_patches
            } else {
                // Binary search the largest fixed-point scale `s / 65536` whose patch grid fits in
                // `max_patches`.
                const SCALE: u64 = 65_536;
                let mut lo: u64 = 1;
                let mut hi: u64 = SCALE;
                let mut best: u64 = 1;
                while lo <= hi {
                    let mid = lo + (hi - lo) / 2;
                    let sw = ((w * mid) / SCALE).max(1);
                    let sh = ((h * mid) / SCALE).max(1);
                    let p = sw.div_ceil(ps).saturating_mul(sh.div_ceil(ps));
                    if p <= max_p {
                        best = p;
                        lo = mid + 1;
                    } else {
                        hi = mid - 1;
                    }
                }
                best
            };

            let scaled = (u128::from(patches) * u128::from(multiplier_num))
                .div_ceil(u128::from(multiplier_den));
            scaled as u64 + u64::from(overhead)
        }
        ImageFormula::Anthropic {
            max_long_edge,
            max_pixels,
            divisor,
        } => {
            let (mut w, mut h) = (u64::from(input.width), u64::from(input.height));
            let max_edge = u64::from(max_long_edge);
            let long = w.max(h);
            if long > max_edge {
                w = (w * max_edge / long).max(1);
                h = (h * max_edge / long).max(1);
            }
            if w.saturating_mul(h) > max_pixels {
                const SCALE: u64 = 65_536;
                let mut lo: u64 = 1;
                let mut hi: u64 = SCALE;
                let mut best_w = 1u64;
                let mut best_h = 1u64;
                while lo <= hi {
                    let mid = lo + (hi - lo) / 2;
                    let sw = ((w * mid) / SCALE).max(1);
                    let sh = ((h * mid) / SCALE).max(1);
                    if sw.saturating_mul(sh) <= max_pixels {
                        best_w = sw;
                        best_h = sh;
                        lo = mid + 1;
                    } else {
                        hi = mid - 1;
                    }
                }
                w = best_w;
                h = best_h;
            }
            w.saturating_mul(h).div_ceil(u64::from(divisor)).max(1)
        }
        ImageFormula::GeminiTile {
            small_threshold,
            small_tokens,
            tile_size,
            tile_tokens,
        } => {
            if input.width <= small_threshold && input.height <= small_threshold {
                u64::from(small_tokens)
            } else {
                let w = u64::from(input.width);
                let h = u64::from(input.height);
                let ts = u64::from(tile_size);
                w.div_ceil(ts) * h.div_ceil(ts) * u64::from(tile_tokens)
            }
        }
        ImageFormula::Fixed { tokens } => u64::from(tokens),
    };

    Ok(tokens as usize)
}

/// Evaluates an [`AudioFormula`] on `input` using deterministic `no_std` integer arithmetic.
pub fn count_audio_formula(formula: AudioFormula, input: AudioInput) -> usize {
    let tokens: u64 = match formula {
        AudioFormula::LinearRate {
            tokens_num,
            tokens_den_ms,
            min_tokens,
            overhead,
        } => {
            if input.duration_ms == 0 {
                u64::from(overhead)
            } else {
                let raw = (u128::from(input.duration_ms) * u128::from(tokens_num))
                    .div_ceil(u128::from(tokens_den_ms)) as u64;
                raw.max(u64::from(min_tokens)) + u64::from(overhead)
            }
        }
        AudioFormula::Chunked {
            chunk_ms,
            tokens_per_chunk,
            overhead,
        } => {
            if input.duration_ms == 0 {
                u64::from(overhead)
            } else {
                input.duration_ms.div_ceil(chunk_ms) * u64::from(tokens_per_chunk)
                    + u64::from(overhead)
            }
        }
    };
    tokens as usize
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    const OPENAI_85_170: ImageFormula = ImageFormula::OpenAiTile {
        low_tokens: 85,
        base_tokens: 85,
        tile_tokens: 170,
        max_dim: 2048,
        short_side: 768,
        tile_size: 512,
    };

    const OPENAI_70_140: ImageFormula = ImageFormula::OpenAiTile {
        low_tokens: 70,
        base_tokens: 70,
        tile_tokens: 140,
        max_dim: 2048,
        short_side: 768,
        tile_size: 512,
    };

    const OPENAI_PATCH_12: ImageFormula = ImageFormula::Patch {
        patch_size: 32,
        max_patches: 1536,
        multiplier_num: 6,
        multiplier_den: 5,
        overhead: 0,
        low_tokens: None,
    };

    const ANTHROPIC: ImageFormula = ImageFormula::Anthropic {
        max_long_edge: 1568,
        max_pixels: 1_150_000,
        divisor: 750,
    };

    const GEMINI: ImageFormula = ImageFormula::GeminiTile {
        small_threshold: 384,
        small_tokens: 258,
        tile_size: 768,
        tile_tokens: 258,
    };

    #[rstest]
    #[case(1024, 1024, ImageDetail::High, 765)]
    #[case(2048, 4096, ImageDetail::High, 1105)]
    #[case(4096, 8192, ImageDetail::Low, 85)]
    #[case(512, 512, ImageDetail::Auto, 255)]
    fn openai_tile_85_170(
        #[case] width: u32,
        #[case] height: u32,
        #[case] detail: ImageDetail,
        #[case] expected: usize,
    ) {
        let got = count_image_formula(
            OPENAI_85_170,
            ImageInput::new(width, height).with_detail(detail),
        )
        .unwrap();
        assert_eq!(got, expected);
    }

    #[rstest]
    #[case(1024, 1024, ImageDetail::High, 630)]
    #[case(1024, 1024, ImageDetail::Low, 70)]
    fn openai_tile_70_140(
        #[case] width: u32,
        #[case] height: u32,
        #[case] detail: ImageDetail,
        #[case] expected: usize,
    ) {
        let got = count_image_formula(
            OPENAI_70_140,
            ImageInput::new(width, height).with_detail(detail),
        )
        .unwrap();
        assert_eq!(got, expected);
    }

    #[rstest]
    #[case(320, 320, 120)]
    #[case(1024, 1024, 1229)]
    #[case(4096, 4096, 1826)]
    fn openai_patch_32_x12(#[case] width: u32, #[case] height: u32, #[case] expected: usize) {
        let got = count_image_formula(OPENAI_PATCH_12, ImageInput::new(width, height)).unwrap();
        assert_eq!(got, expected);
    }

    #[rstest]
    #[case(1000, 1000, 1334)]
    #[case(200, 200, 54)]
    #[case(3000, 3000, 1533)]
    fn anthropic_image(#[case] width: u32, #[case] height: u32, #[case] expected: usize) {
        let got = count_image_formula(ANTHROPIC, ImageInput::new(width, height)).unwrap();
        assert_eq!(got, expected);
    }

    #[rstest]
    #[case(384, 384, 258)]
    #[case(385, 384, 258)]
    #[case(1024, 1024, 1032)]
    fn gemini_tile(#[case] width: u32, #[case] height: u32, #[case] expected: usize) {
        let got = count_image_formula(GEMINI, ImageInput::new(width, height)).unwrap();
        assert_eq!(got, expected);
    }

    #[rstest]
    fn rejects_zero_dimensions() {
        assert_eq!(
            count_image_formula(OPENAI_85_170, ImageInput::new(0, 100)),
            Err(MediaError::InvalidDimensions {
                width: 0,
                height: 100
            })
        );
        assert_eq!(
            count_image_formula(OPENAI_85_170, ImageInput::new(100, 0)),
            Err(MediaError::InvalidDimensions {
                width: 100,
                height: 0
            })
        );
    }

    #[rstest]
    #[case(0, 0)]
    #[case(1, 1)]
    #[case(1000, 10)]
    #[case(10_000, 100)]
    fn openai_audio_10tps(#[case] duration_ms: u64, #[case] expected: usize) {
        let formula = AudioFormula::LinearRate {
            tokens_num: 1,
            tokens_den_ms: 100,
            min_tokens: 1,
            overhead: 0,
        };
        assert_eq!(
            count_audio_formula(formula, AudioInput::from_ms(duration_ms)),
            expected
        );
    }

    #[rstest]
    #[case(0, 0)]
    #[case(1000, 32)]
    #[case(60_000, 1920)]
    fn gemini_audio_32tps(#[case] duration_ms: u64, #[case] expected: usize) {
        let formula = AudioFormula::LinearRate {
            tokens_num: 32,
            tokens_den_ms: 1000,
            min_tokens: 1,
            overhead: 0,
        };
        assert_eq!(
            count_audio_formula(formula, AudioInput::from_ms(duration_ms)),
            expected
        );
    }
}
