//! Deterministic analytical token counters for non-text modalities (images and audio).

use core::fmt;
use core::num::NonZeroU32;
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
    /// Every detail level, in [`Self::as_u8`] order.
    pub const ALL: [Self; 3] = [Self::Auto, Self::Low, Self::High];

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
    /// Width in pixels.
    pub width: NonZeroU32,
    /// Height in pixels.
    pub height: NonZeroU32,
    /// Detail level.
    pub detail: ImageDetail,
}

impl ImageInput {
    /// Creates an image input with [`ImageDetail::Auto`], or fails if a side is zero.
    #[inline]
    pub const fn new(width: u32, height: u32) -> Result<Self, MediaError> {
        match (NonZeroU32::new(width), NonZeroU32::new(height)) {
            (Some(width), Some(height)) => Ok(Self {
                width,
                height,
                detail: ImageDetail::Auto,
            }),
            _ => Err(MediaError::InvalidDimensions { width, height }),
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

/// Why a media input is not countable.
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
    pub fn count(&self, input: ImageInput) -> usize {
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

/// Image sides in pixels. Each is at most `u32::MAX`, so a product of two never overflows `u64`.
#[derive(Clone, Copy)]
struct Size {
    w: u64,
    h: u64,
}

impl Size {
    fn long(self) -> u64 {
        self.w.max(self.h)
    }

    fn short(self) -> u64 {
        self.w.min(self.h)
    }

    fn area(self) -> u64 {
        self.w * self.h
    }

    /// How many `side`-by-`side` cells cover the image.
    fn cells(self, side: NonZeroU32) -> u64 {
        let side = u64::from(side.get());
        self.w.div_ceil(side) * self.h.div_ceil(side)
    }

    /// Scales by `num / den`, which must be at most 1, keeping each side at least one pixel.
    fn scaled(self, num: u64, den: u64) -> Self {
        Self {
            w: (self.w * num / den).max(1),
            h: (self.h * num / den).max(1),
        }
    }

    /// Scales down so that `side`, one of this image's sides, is at most `max`.
    fn shrink_side_to(self, side: u64, max: NonZeroU32) -> Self {
        let max = u64::from(max.get());
        if side <= max {
            self
        } else {
            self.scaled(max, side)
        }
    }

    /// The largest proportional downscale that satisfies `fits`, which must hold for a single
    /// pixel and for every size smaller than one it holds for.
    fn shrink_until(self, fits: impl Fn(Self) -> bool) -> Self {
        if fits(self) {
            return self;
        }
        // At least one step per pixel of the long side, so the smallest step is a single pixel.
        let den = self.long().next_power_of_two().max(1 << 16);
        let (mut fitting, mut too_large) = (1, den);
        while too_large - fitting > 1 {
            let mid = fitting + (too_large - fitting) / 2;
            if fits(self.scaled(mid, den)) {
                fitting = mid;
            } else {
                too_large = mid;
            }
        }
        self.scaled(fitting, den)
    }
}

/// The only narrowing of a media count: formulas evaluate in `u128`, which holds every result of
/// their `u32` and `u64` parameters.
fn saturate(tokens: u128) -> usize {
    usize::try_from(tokens).unwrap_or(usize::MAX)
}

/// Evaluates an [`ImageFormula`] on `input` using deterministic `no_std` integer arithmetic.
/// A count above `usize::MAX` saturates.
pub fn count_image_formula(formula: ImageFormula, input: ImageInput) -> usize {
    let size = Size {
        w: u64::from(input.width.get()),
        h: u64::from(input.height.get()),
    };
    let low = input.detail == ImageDetail::Low;

    saturate(match formula {
        ImageFormula::OpenAiTile { low_tokens, .. } if low => u128::from(low_tokens),
        ImageFormula::OpenAiTile {
            base_tokens,
            tile_tokens,
            max_dim,
            short_side,
            tile_size,
            ..
        } => {
            let size = size.shrink_side_to(size.long(), max_dim);
            let size = size.shrink_side_to(size.short(), short_side);
            u128::from(base_tokens) + u128::from(size.cells(tile_size)) * u128::from(tile_tokens)
        }
        ImageFormula::Patch {
            low_tokens: Some(low_tokens),
            ..
        } if low => u128::from(low_tokens),
        ImageFormula::Patch {
            patch_size,
            max_patches,
            multiplier_num,
            multiplier_den,
            overhead,
            ..
        } => {
            let max_patches = u64::from(max_patches.get());
            let patches = size
                .shrink_until(|size| size.cells(patch_size) <= max_patches)
                .cells(patch_size);
            (u128::from(patches) * u128::from(multiplier_num))
                .div_ceil(u128::from(multiplier_den.get()))
                + u128::from(overhead)
        }
        ImageFormula::Anthropic {
            max_long_edge,
            max_pixels,
            divisor,
        } => {
            let area = size
                .shrink_side_to(size.long(), max_long_edge)
                .shrink_until(|size| size.area() <= max_pixels.get())
                .area();
            u128::from(area.div_ceil(u64::from(divisor.get())))
        }
        ImageFormula::GeminiTile {
            small_threshold,
            small_tokens,
            ..
        } if size.long() <= u64::from(small_threshold) => u128::from(small_tokens),
        ImageFormula::GeminiTile {
            tile_size,
            tile_tokens,
            ..
        } => u128::from(size.cells(tile_size)) * u128::from(tile_tokens),
        ImageFormula::Fixed { tokens } => u128::from(tokens),
    })
}

/// Evaluates an [`AudioFormula`] on `input` using deterministic `no_std` integer arithmetic.
/// A count above `usize::MAX` saturates.
pub fn count_audio_formula(formula: AudioFormula, input: AudioInput) -> usize {
    let duration_ms = u128::from(input.duration_ms);
    let (tokens, overhead) = match formula {
        AudioFormula::LinearRate {
            tokens_num,
            tokens_den_ms,
            min_tokens,
            overhead,
        } => {
            let tokens =
                (duration_ms * u128::from(tokens_num)).div_ceil(tokens_den_ms.get().into());
            (tokens.max(min_tokens.into()), overhead)
        }
        AudioFormula::Chunked {
            chunk_ms,
            tokens_per_chunk,
            overhead,
        } => (
            duration_ms.div_ceil(chunk_ms.get().into()) * u128::from(tokens_per_chunk),
            overhead,
        ),
    };
    let tokens = if duration_ms == 0 { 0 } else { tokens };
    saturate(tokens + u128::from(overhead))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use core::num::NonZeroU64;

    use super::*;

    #[rstest]
    fn details_are_listed_in_code_order() {
        for (code, detail) in (0..).zip(ImageDetail::ALL) {
            assert_eq!(detail.as_u8(), code);
            assert_eq!(ImageDetail::from_u8(code), Some(detail));
        }
        assert_eq!(ImageDetail::from_u8(ImageDetail::ALL.len() as u8), None);
    }

    const fn nz32(n: u32) -> NonZeroU32 {
        NonZeroU32::new(n).unwrap()
    }

    const fn nz64(n: u64) -> NonZeroU64 {
        NonZeroU64::new(n).unwrap()
    }

    fn image(width: u32, height: u32) -> ImageInput {
        ImageInput::new(width, height).unwrap()
    }

    const OPENAI_85_170: ImageFormula = ImageFormula::OpenAiTile {
        low_tokens: 85,
        base_tokens: 85,
        tile_tokens: 170,
        max_dim: nz32(2048),
        short_side: nz32(768),
        tile_size: nz32(512),
    };

    const OPENAI_70_140: ImageFormula = ImageFormula::OpenAiTile {
        low_tokens: 70,
        base_tokens: 70,
        tile_tokens: 140,
        max_dim: nz32(2048),
        short_side: nz32(768),
        tile_size: nz32(512),
    };

    const OPENAI_PATCH_12: ImageFormula = ImageFormula::Patch {
        patch_size: nz32(32),
        max_patches: nz32(1536),
        multiplier_num: 6,
        multiplier_den: nz32(5),
        overhead: 0,
        low_tokens: None,
    };

    const ANTHROPIC: ImageFormula = ImageFormula::Anthropic {
        max_long_edge: nz32(1568),
        max_pixels: nz64(1_150_000),
        divisor: nz32(750),
    };

    const GEMINI: ImageFormula = ImageFormula::GeminiTile {
        small_threshold: 384,
        small_tokens: 258,
        tile_size: nz32(768),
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
        let got = count_image_formula(OPENAI_85_170, image(width, height).with_detail(detail));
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
        let got = count_image_formula(OPENAI_70_140, image(width, height).with_detail(detail));
        assert_eq!(got, expected);
    }

    #[rstest]
    #[case(320, 320, 120)]
    #[case(1024, 1024, 1229)]
    #[case(4096, 4096, 1826)]
    fn openai_patch_32_x12(#[case] width: u32, #[case] height: u32, #[case] expected: usize) {
        let got = count_image_formula(OPENAI_PATCH_12, image(width, height));
        assert_eq!(got, expected);
    }

    #[rstest]
    #[case(1000, 1000, 1334)]
    #[case(200, 200, 54)]
    #[case(3000, 3000, 1533)]
    fn anthropic_image(#[case] width: u32, #[case] height: u32, #[case] expected: usize) {
        let got = count_image_formula(ANTHROPIC, image(width, height));
        assert_eq!(got, expected);
    }

    #[rstest]
    #[case(384, 384, 258)]
    #[case(385, 384, 258)]
    #[case(1024, 1024, 1032)]
    fn gemini_tile(#[case] width: u32, #[case] height: u32, #[case] expected: usize) {
        let got = count_image_formula(GEMINI, image(width, height));
        assert_eq!(got, expected);
    }

    #[rstest]
    fn rejects_zero_dimensions() {
        assert_eq!(
            ImageInput::new(0, 100),
            Err(MediaError::InvalidDimensions {
                width: 0,
                height: 100
            })
        );
        assert_eq!(
            ImageInput::new(100, 0),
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
            tokens_den_ms: nz64(100),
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
            tokens_den_ms: nz64(1000),
            min_tokens: 1,
            overhead: 0,
        };
        assert_eq!(
            count_audio_formula(formula, AudioInput::from_ms(duration_ms)),
            expected
        );
    }

    // The patch and pixel limits bind at every size a header can claim.
    #[rstest]
    #[case(65_535, 65_535)]
    #[case(65_537, 65_537)]
    #[case(1 << 24, 1 << 24)]
    #[case(u32::MAX, u32::MAX)]
    fn huge_squares_shrink_to_the_limit(#[case] width: u32, #[case] height: u32) {
        // 39 * 39 patches * 1.2 and 1072 * 1072 pixels / 750.
        let patches = count_image_formula(OPENAI_PATCH_12, image(width, height));
        assert_eq!(patches, 1826);
        let pixels = count_image_formula(ANTHROPIC, image(width, height));
        assert!((1530..=1534).contains(&pixels), "{pixels}");
    }

    #[rstest]
    #[case(u32::MAX, 1)]
    #[case(1, u32::MAX)]
    #[case(u32::MAX, u32::MAX)]
    fn extreme_sizes_stay_in_range(#[case] width: u32, #[case] height: u32) {
        let input = image(width, height);
        assert!((1..=1844).contains(&count_image_formula(OPENAI_PATCH_12, input)));
        assert!((1..=1534).contains(&count_image_formula(ANTHROPIC, input)));
        assert!(count_image_formula(OPENAI_85_170, input) >= 255);
    }

    #[rstest]
    fn counts_saturate_instead_of_wrapping() {
        let one_pixel_tiles = ImageFormula::GeminiTile {
            small_threshold: 0,
            small_tokens: 0,
            tile_size: nz32(1),
            tile_tokens: u32::MAX,
        };
        assert_eq!(
            count_image_formula(one_pixel_tiles, image(u32::MAX, u32::MAX)),
            usize::MAX
        );
        let audio = AudioFormula::LinearRate {
            tokens_num: u64::MAX,
            tokens_den_ms: nz64(1),
            min_tokens: 0,
            overhead: u32::MAX,
        };
        assert_eq!(
            count_audio_formula(audio, AudioInput::from_ms(u64::MAX)),
            usize::MAX
        );
    }
}
