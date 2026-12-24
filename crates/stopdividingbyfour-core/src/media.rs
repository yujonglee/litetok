//! Deterministic analytical token counters for non-text modalities (images, audio and video).

use core::fmt;
use core::num::NonZeroU32;
use core::str::FromStr;

use stopdividingbyfour_registry::{
    AudioFormula, AudioSpecId, ImageFormula, ImageSpecId, SmallSide, VideoFormula, VideoSpecId,
};
use strum::VariantArray;

/// Image detail level requested from the provider.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, VariantArray)]
pub enum ImageDetail {
    /// The model's default, which can cost more than high detail.
    #[default]
    Auto,
    /// Coarse mode. Some models spend as many tokens on it as on high detail, or more.
    Low,
    /// Standard high-fidelity mode.
    High,
}

impl ImageDetail {
    /// Every detail level, in [`Self::as_u8`] order.
    pub const ALL: &'static [Self] = Self::VARIANTS;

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
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("invalid image detail; expected \"auto\", \"low\", or \"high\"")]
pub struct ParseImageDetailError;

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

/// Per-frame budget for video token counting.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[repr(u8)]
#[derive(VariantArray)]
pub enum VideoResolution {
    #[default]
    Default = 0,
    Low = 1,
    Medium = 2,
    High = 3,
}

impl VideoResolution {
    /// Every resolution in C and WebAssembly code order.
    pub const ALL: &'static [Self] = Self::VARIANTS;

    /// Lowercase option name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    /// Resolution code shared by C and WebAssembly.
    pub const fn from_u8(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Default),
            1 => Some(Self::Low),
            2 => Some(Self::Medium),
            3 => Some(Self::High),
            _ => None,
        }
    }
}

/// Invalid [`VideoResolution`] string.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParseVideoResolutionError;

impl ParseVideoResolutionError {
    /// Static text for bindings that cannot format errors.
    pub const MESSAGE: &'static str = "expected video resolution default, low, medium or high";
}

impl fmt::Display for ParseVideoResolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::MESSAGE)
    }
}

impl core::error::Error for ParseVideoResolutionError {}

impl FromStr for VideoResolution {
    type Err = ParseVideoResolutionError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .iter()
            .copied()
            .find(|resolution| resolution.as_str() == name)
            .ok_or(ParseVideoResolutionError)
    }
}

/// One clipped video, selected frame sequence or observed tool read.
/// Dynamic sampling and transcript extraction require more than a duration.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct VideoInput {
    /// Duration after clipping, in milliseconds.
    pub duration_ms: u64,
    pub resolution: VideoResolution,
    /// Include the soundtrack once in the video subtotal.
    pub include_audio: bool,
    milli_fps: Option<u16>,
    /// Source size, or processed frame size for already sampled inputs.
    pub dimensions: Option<(u32, u32)>,
    /// Frames in the clipped source, before provider sampling.
    pub source_frames: Option<u32>,
    /// Actual frames after sampling, for a processor or a single tool read.
    pub sampled_frames: Option<u32>,
}

impl VideoInput {
    /// Model defaults for resolution and sampling, with audio when processed.
    pub const fn from_ms(duration_ms: u64) -> Self {
        Self {
            duration_ms,
            resolution: VideoResolution::Default,
            include_audio: true,
            milli_fps: None,
            dimensions: None,
            source_frames: None,
            sampled_frames: None,
        }
    }

    pub const fn from_secs(seconds: u64) -> Self {
        Self::from_ms(seconds.saturating_mul(1000))
    }

    /// Fixed sample rate in frames per second, from 0.001 through 24
    /// in steps of 0.001 (for example, 0.5 is one sample every two seconds).
    pub fn with_fps(mut self, fps: f64) -> Option<Self> {
        if !(0.001..=24.0).contains(&fps) {
            return None;
        }
        let milli_fps = (fps * 1000.0 + 0.5) as u16;
        // Multiplication by 0.001 can round one floating-point step away from division.
        let canonical = f64::from(milli_fps) / 1000.0;
        if (canonical - fps).abs() > canonical * f64::EPSILON {
            return None;
        }
        self.milli_fps = Some(milli_fps);
        Some(self)
    }

    /// Use source dimensions for files, or the processed size for a grid or tool read.
    #[must_use]
    pub const fn with_dimensions(mut self, width: u32, height: u32) -> Self {
        self.dimensions = Some((width, height));
        self
    }

    /// Set the frame count before sampling for the clipped duration.
    #[must_use]
    pub const fn with_source_frames(mut self, frames: u32) -> Self {
        self.source_frames = Some(frames);
        self
    }

    /// Set the actual frame count. Omit the sampling rate and source count.
    #[must_use]
    pub const fn with_sampled_frames(mut self, frames: u32) -> Self {
        self.sampled_frames = Some(frames);
        self
    }

    #[must_use]
    pub const fn with_resolution(mut self, resolution: VideoResolution) -> Self {
        self.resolution = resolution;
        self
    }

    /// Set to false for silent video, frames-only processing, or separately counted audio.
    #[must_use]
    pub const fn with_audio(mut self, include_audio: bool) -> Self {
        self.include_audio = include_audio;
        self
    }
}

/// Why a media input is not countable.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MediaError {
    /// The selected rule requires different input metadata or processing options.
    #[error("{0}")]
    InvalidVideo(&'static str),
    /// Width or height was zero.
    #[error("image dimensions must be positive, got {width}x{height}")]
    InvalidDimensions { width: u32, height: u32 },
}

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

/// A named video token-counting specification.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct VideoSpec<'a> {
    /// Specification ID, such as `"gemini-video-2"`.
    pub id: VideoSpecId<'a>,
    /// Analytical formula.
    pub formula: VideoFormula,
}

impl VideoSpec<'_> {
    /// Computes the token count for `input`.
    #[inline]
    pub fn count(&self, input: VideoInput) -> Result<usize, MediaError> {
        count_video_formula(self.formula, input)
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

    /// Scales down so that the long side is at most `max`, rounding to the nearest pixel.
    fn fit_long_side(self, max: NonZeroU32) -> Self {
        let (max, long) = (u64::from(max.get()), self.long());
        if long <= max {
            return self;
        }
        let round = |side: u64| ((side * max + long / 2) / long).max(1);
        Self {
            w: round(self.w),
            h: round(self.h),
        }
    }

    /// Whole cells that fit a budget at the original aspect ratio, at least one per axis.
    fn budget_grid(self, budget: u64) -> (u64, u64) {
        let columns = (budget * self.w / self.h).isqrt().clamp(1, budget);
        let rows = (budget * self.h / self.w).isqrt().clamp(1, budget);
        (columns, rows)
    }

    fn ensure_min_side(self, min: NonZeroU32) -> Self {
        let min = u64::from(min.get());
        let short = self.short();
        if short >= min {
            return self;
        }
        let enlarge = |side: u64| (side * min / short).min(u64::from(u32::MAX));
        Self {
            w: enlarge(self.w),
            h: enlarge(self.h),
        }
    }

    /// Qwen rounds to the nearest merged patch first. When that grid falls outside the
    /// budget, start again from the original aspect ratio and round in the direction of fit.
    fn smart_resize(
        self,
        patch: NonZeroU32,
        min: NonZeroU32,
        max: NonZeroU32,
        small_side: SmallSide,
    ) -> (u64, u64) {
        let size = if small_side == SmallSide::Scale {
            self.ensure_min_side(patch)
        } else {
            self
        };
        let (patch, min, max) = (
            u64::from(patch.get()),
            u64::from(min.get()),
            u64::from(max.get()),
        );
        let round = |side| match small_side {
            SmallSide::Cohere => (side + patch / 2) / patch,
            SmallSide::Clamp => round_half_even(side, patch).max(1),
            _ => round_half_even(side, patch),
        };
        let (columns, rows) = (round(size.w), round(size.h));
        let cells = columns * rows;
        if cells > max && small_side == SmallSide::Cohere {
            // The order matters at exact boundaries. For 2048² the scaled side
            // is just below 1568, dropping a row and a column on both models.
            let pixels = max as f64 * (patch * patch) as f64;
            let scale = libm::sqrt((size.w * size.h) as f64 / pixels);
            let fit = |side: u64| ((side as f64 / scale / patch as f64) as u64).clamp(1, max);
            (fit(size.w), fit(size.h))
        } else if cells > max {
            size.budget_grid(max)
        } else if cells < min {
            // ceil(sqrt(n / d)) = 1 + floor(sqrt((n - 1) / d)) for positive integers.
            let columns = 1 + ((min * size.w - 1) / size.h).isqrt();
            let rows = 1 + ((min * size.h - 1) / size.w).isqrt();
            (columns.min(max), rows.min(max))
        } else {
            (columns, rows)
        }
    }

    /// Minimize |width / height - columns / rows| by cross multiplication.
    /// On ties, use a larger grid if the image fills more than half its area.
    fn aspect_grid(self, tile: NonZeroU32, minimum: u64, limit: u8) -> (u64, u64) {
        let tile = u128::from(tile.get());
        let mut best = 0;
        let (mut error, mut denominator) = (0, 1);
        for count in minimum..=u64::from(limit) {
            for rows in 1..=count {
                if count % rows != 0 {
                    continue;
                }
                let columns = count / rows;
                let diff = (self.w * rows).abs_diff(self.h * columns);
                let closer = diff * denominator < error * rows;
                let tie = diff * denominator == error * rows;
                let filled = 2 * u128::from(self.w * self.h) > tile * tile * u128::from(count);
                if best == 0 || closer || (tie && filled) {
                    best = count;
                    error = diff;
                    denominator = rows;
                }
            }
        }
        (best / denominator, denominator)
    }

    fn phi4(self, tile: NonZeroU32, limit: u8, patch: NonZeroU32) -> u128 {
        let side = u64::from(tile.get());
        let (columns, rows) = if self.cells(tile) <= u64::from(limit) {
            (self.w.div_ceil(side), self.h.div_ceil(side))
        } else {
            self.aspect_grid(tile, 1, limit)
        };
        // Fit into the canvas, excluding the padding masked out by the processor.
        let (num, den) = if columns * self.h < rows * self.w {
            (columns * side, self.w)
        } else {
            (rows * side, self.h)
        };
        let patches = |edge: u64| {
            (u128::from(edge) * u128::from(num) / u128::from(den))
                .max(1)
                .div_ceil(u128::from(patch.get()))
        };
        let global = u128::from(side.div_ceil(u64::from(patch.get())));
        global * (global + 1) + 1 + patches(self.h) * (patches(self.w) + 1)
    }

    fn nemotron_grid(self, patch: NonZeroU32, min: NonZeroU32, max: NonZeroU32) -> u64 {
        let patch = u64::from(patch.get());
        let round = |side| round_half_even(2 * side + patch, 2 * patch).min(u64::from(u32::MAX));
        let mut grid = Self {
            w: round(self.w),
            h: round(self.h),
        };
        let max = u64::from(max.get());
        if grid.w * grid.h > max {
            (grid.w, grid.h) = grid.budget_grid(max);
        }
        if grid.w * grid.h < u64::from(min.get()) {
            let min = u64::from(min.get());
            (grid.w, grid.h) = (
                1 + ((min * grid.w - 1) / grid.h).isqrt(),
                1 + ((min * grid.h - 1) / grid.w).isqrt(),
            );
        }
        // The processor spends any remaining budget on height first.
        let even = |side: u64, other: u64| {
            if side.is_multiple_of(2) {
                side
            } else if (side + 1) * other <= max {
                side + 1
            } else {
                (side - 1).max(2)
            }
        };
        grid.h = even(grid.h, grid.w);
        grid.w = even(grid.w, grid.h);
        (grid.w / 2) * (grid.h / 2)
    }

    fn deepseek_v41(self, min_pixels: NonZeroU32) -> u128 {
        let min = u64::from(min_pixels.get());
        let (w, h) = if self.w * self.h < min {
            (
                (min * self.w / self.h).isqrt(),
                (min * self.h / self.w).isqrt(),
            )
        } else {
            (self.w, self.h)
        };
        let tokens = |columns: u64, rows: u64| u128::from(rows * (columns + 1) + 2);
        let initial = tokens(w.div_ceil(42), h.div_ceil(42));
        if initial <= 1024 {
            return initial;
        }
        // Solve rows * (columns + 1) = 1022 with rows / columns = h / w.
        // Floor both roots, then use the smaller scale on the original 14px patch grid.
        let (w, h) = (u128::from(w), u128::from(h));
        let columns = ((1 + 4 * 1022 * w / h).isqrt() - 1) / 2;
        let rows = ((h * h + 4 * 1022 * h * w).isqrt() - h) / (2 * w);
        if columns == 0 || rows == 0 {
            // A single column of 511 rows or a single row of 1021 columns.
            return 1024;
        }
        let (num, den) = if columns * h <= rows * w {
            (columns, w)
        } else {
            (rows, h)
        };
        let grid = |edge: u128| (edge * 3 * num / den).div_ceil(3);
        grid(h) * (grid(w) + 1) + 2
    }

    fn moon_vit(self, patch: NonZeroU32, max_edge: NonZeroU32, budget: NonZeroU32) -> u128 {
        let patch = u64::from(patch.get());
        let patches = (self.w / patch).max(1) * (self.h / patch).max(1);
        let fitted = self.shrink_side_to(self.long(), max_edge);
        // Apply the smaller of the side and area scales to the original dimensions.
        let cells = |side: u64, limit: u64| {
            let square = u128::from(side * side) * u128::from(budget.get()) / u128::from(patches);
            square
                .isqrt()
                .clamp(1, u128::from(limit))
                .div_ceil(u128::from(2 * patch))
        };
        cells(self.w, fitted.w) * cells(self.h, fitted.h)
    }

    fn best_fit_tiles(self, tile: NonZeroU32, limit: u8) -> u64 {
        let needed = self.cells(tile);
        let limit = u64::from(limit);
        if needed <= limit {
            return needed;
        }
        // Choose the canvas requiring the least downscaling, breaking ties by area.
        // Compare scales after cancelling the common factor tile / (width * height).
        let (mut best_scale, mut tiles) = (0, 0);
        for columns in 1..=limit {
            for rows in 1..=limit / columns {
                let scale = (columns * self.h).min(rows * self.w);
                let area = columns * rows;
                if scale > best_scale || (scale == best_scale && area < tiles) {
                    best_scale = scale;
                    tiles = area;
                }
            }
        }
        tiles
    }

    /// OpenAI's downscale to a patch budget: fill the budget at the image's aspect ratio, then
    /// shrink until one side is a whole number of patches.
    ///
    /// The documented `shrink_factor * min(floor(x) / x, floor(y) / y)`, where `x` and `y` are the
    /// scaled sides in patches, equals `min(patch * floor(x) / w, patch * floor(y) / h)`, and
    /// `x = sqrt(budget * w / h)`.
    fn fit_patches(self, patch: NonZeroU32, budget: NonZeroU32) -> Self {
        let budget = u64::from(budget.get());
        if self.cells(patch) <= budget {
            return self;
        }
        let patch = u64::from(patch.get());
        let (columns, rows) = self.budget_grid(budget);
        if u128::from(columns) * u128::from(self.h) <= u128::from(rows) * u128::from(self.w) {
            self.scaled(patch * columns, self.w)
        } else {
            self.scaled(patch * rows, self.h)
        }
    }

    /// The largest proportional downscale that satisfies `fits`, by whole pixels of the long side
    /// with the short side rounded half to even, as Anthropic's reference implementation does.
    fn shrink_until(self, fits: impl Fn(Self) -> bool) -> Self {
        if fits(self) {
            return self;
        }
        let (long, short) = (self.long(), self.short());
        let at = |side: u64| {
            let other = round_half_even(side * short, long).max(1);
            if self.w >= self.h {
                Self { w: side, h: other }
            } else {
                Self { w: other, h: side }
            }
        };
        let (mut fitting, mut too_large) = (1, long);
        while too_large - fitting > 1 {
            let mid = fitting + (too_large - fitting) / 2;
            if fits(at(mid)) {
                fitting = mid;
            } else {
                too_large = mid;
            }
        }
        at(fitting)
    }
}

fn round_half_even(num: u64, den: u64) -> u64 {
    let (quotient, twice) = (num / den, num % den * 2);
    quotient + u64::from(twice > den || (twice == den && quotient % 2 == 1))
}

/// The only narrowing of a media count: formulas evaluate in `u128`, which holds every result of
/// their `u32` and `u64` parameters.
fn saturate(tokens: u128) -> usize {
    usize::try_from(tokens).unwrap_or(usize::MAX)
}

// Bump the registry's MEDIA_RULE for changed counts or new wire variants.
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
            patch_size,
            multiplier_num,
            multiplier_den,
            low,
            high,
            auto,
        } => {
            let limits = match input.detail {
                ImageDetail::Low => low,
                ImageDetail::High => high,
                ImageDetail::Auto => auto,
            };
            let size = limits.max_dim.map_or(size, |max| size.fit_long_side(max));
            let size = limits
                .max_patches
                .map_or(size, |budget| size.fit_patches(patch_size, budget));
            (u128::from(size.cells(patch_size)) * u128::from(multiplier_num))
                .div_ceil(u128::from(multiplier_den.get()))
        }
        ImageFormula::AnthropicPatch {
            patch_size,
            max_edge,
            max_patches,
        } => {
            let patch = u64::from(patch_size.get());
            let size = size.shrink_until(|size| {
                size.long().div_ceil(patch) * patch <= u64::from(max_edge.get())
                    && size.cells(patch_size) <= u64::from(max_patches.get())
            });
            u128::from(size.cells(patch_size))
        }
        ImageFormula::SmartResize {
            patch_size,
            min_patches,
            max_patches,
            small_side,
            row_tokens,
            boundary_tokens,
        } => {
            let (columns, rows) =
                size.smart_resize(patch_size, min_patches, max_patches, small_side);
            u128::from(rows) * u128::from(columns + u64::from(row_tokens))
                + u128::from(boundary_tokens)
        }
        ImageFormula::Inkling { patch_size } => {
            let patch = u64::from(patch_size.get());
            u128::from(size.w / patch + 1) * u128::from(size.h.div_ceil(patch))
        }
        ImageFormula::DeepSeekV41 {
            min_pixels,
            low_max_dim,
        } => {
            let fitted = low_max_dim
                .filter(|_| low)
                .map_or(size, |max| size.shrink_side_to(size.long(), max));
            fitted.deepseek_v41(min_pixels)
        }
        ImageFormula::NemotronGrid {
            patch_size,
            min_patches,
            max_patches,
        } => u128::from(size.nemotron_grid(patch_size, min_patches, max_patches)),
        ImageFormula::Phi4Tile {
            tile_size,
            max_tiles,
            patch_size,
        } => size.phi4(tile_size, max_tiles.get(), patch_size),
        ImageFormula::AspectTile {
            tile_size,
            max_tiles,
            tile_tokens,
        } => {
            let (columns, rows) = size.aspect_grid(tile_size, 1, max_tiles.get());
            let tiles = columns * rows;
            u128::from(tiles + u64::from(tiles > 1)) * u128::from(tile_tokens.get())
        }
        ImageFormula::LiquidTile {
            patch_size,
            min_patches,
            max_patches,
            tile_size,
            max_tiles,
        } => {
            let (columns, rows) =
                size.smart_resize(patch_size, min_patches, max_patches, SmallSide::Clamp);
            let patch = u64::from(patch_size.get());
            let rounded = |side| u128::from((round_half_even(side, patch) * patch).max(patch / 2));
            let tile = u128::from(tile_size.get());
            let tiles =
                if max_tiles.get() >= 2 && rounded(size.w) * rounded(size.h) > 2 * tile * tile {
                    let (columns, rows) = size.aspect_grid(tile_size, 2, max_tiles.get());
                    columns * rows
                } else {
                    0
                };
            u128::from(columns * rows) + u128::from(tiles) * u128::from(max_patches.get())
        }
        ImageFormula::GeminiCrop {
            max_dim,
            small_threshold,
            min_crop,
            max_crop,
            crop_tokens,
        } => {
            let fitted = size.shrink_side_to(size.long(), max_dim);
            let crops = if fitted.long() <= u64::from(small_threshold.get()) {
                1
            } else {
                let crop = (2 * fitted.short() / 3)
                    .max(u64::from(min_crop.get()))
                    .min(u64::from(max_crop.get()));
                fitted.w.div_ceil(crop) * fitted.h.div_ceil(crop)
            };
            u128::from(crops) * u128::from(crop_tokens.get())
        }
        ImageFormula::MoonVit {
            patch_size,
            max_edge,
            max_patches,
        } => size.moon_vit(patch_size, max_edge, max_patches),
        ImageFormula::BudgetGrid { max_patches, .. } => {
            let (columns, rows) = size.budget_grid(u64::from(max_patches.get()));
            u128::from(columns * rows)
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
        ImageFormula::CohereTile {
            auto_threshold,
            max_dim,
            short_side,
            tile_size,
            tile_tokens,
        } => {
            let preview_only = low
                || (input.detail == ImageDetail::Auto
                    && size.long() <= u64::from(auto_threshold.get()));
            let tiles = if preview_only {
                0
            } else {
                let fitted = size.shrink_side_to(size.long(), max_dim);
                fitted
                    .shrink_side_to(fitted.short(), short_side)
                    .cells(tile_size)
            };
            (1 + u128::from(tiles)) * u128::from(tile_tokens.get())
        }
        ImageFormula::CohereVision {
            tile_size,
            max_tiles,
            aspect_grid,
        } => {
            let tiles = if low {
                1
            } else if aspect_grid {
                let (columns, rows) = size.aspect_grid(tile_size, 1, max_tiles.get());
                columns * rows
            } else {
                size.best_fit_tiles(tile_size, max_tiles.get())
            };
            // Each view has 256 patches and a newline. A multi-tile grid adds
            // one global view, with start/end tokens around the entire image.
            u128::from(tiles + u64::from(tiles > 1)) * 257 + 2
        }
        ImageFormula::BestFitTile {
            tile_size,
            max_tiles,
            tile_tokens,
            boundary_tokens,
        } => {
            let tiles = size.best_fit_tiles(tile_size, max_tiles.get());
            u128::from(tiles + u64::from(tiles > 1)) * u128::from(tile_tokens.get())
                + u128::from(boundary_tokens)
        }
        ImageFormula::PixelArea {
            min_pixels,
            max_pixels,
            pixels_per_token,
        } => {
            let pixels = (size.w * size.h)
                .max(u64::from(min_pixels.get()))
                .min(u64::from(max_pixels.get()));
            u128::from(pixels / u64::from(pixels_per_token.get()))
        }
        ImageFormula::Fixed { low_tokens, .. } if low => u128::from(low_tokens),
        ImageFormula::Fixed { tokens, .. } => u128::from(tokens),
    })
}

// Bump the registry's MEDIA_RULE for changed counts or new wire variants.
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

mod video;
pub use video::count_video_formula;

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use core::num::NonZeroU64;

    use stopdividingbyfour_registry::PatchLimits;

    use super::*;

    #[rstest]
    fn details_are_listed_in_code_order() {
        for (code, &detail) in (0..).zip(ImageDetail::ALL) {
            assert_eq!(detail.as_u8(), code);
            assert_eq!(ImageDetail::from_u8(code), Some(detail));
        }
        assert_eq!(ImageDetail::from_u8(ImageDetail::ALL.len() as u8), None);
    }

    #[test]
    fn video_resolutions_are_listed_in_code_order() {
        for (code, &resolution) in (0..).zip(VideoResolution::ALL) {
            assert_eq!(resolution as u8, code);
            assert_eq!(VideoResolution::from_u8(code), Some(resolution));
            assert_eq!(resolution.as_str().parse(), Ok(resolution));
        }
        assert_eq!(
            VideoResolution::from_u8(VideoResolution::ALL.len() as u8),
            None
        );
        assert!("ultra_high".parse::<VideoResolution>().is_err());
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

    #[test]
    fn liquid_single_tile_budget_uses_only_the_thumbnail() {
        let formula = ImageFormula::LiquidTile {
            patch_size: nz32(32),
            min_patches: nz32(64),
            max_patches: nz32(256),
            tile_size: nz32(512),
            max_tiles: core::num::NonZeroU8::MIN,
        };
        assert_eq!(count_image_formula(formula, image(1024, 1024)), 256);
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

    const fn limits(max_dim: u32, max_patches: u32) -> PatchLimits {
        PatchLimits {
            max_dim: NonZeroU32::new(max_dim),
            max_patches: NonZeroU32::new(max_patches),
        }
    }

    const GPT_5_4: ImageFormula = ImageFormula::Patch {
        patch_size: nz32(32),
        multiplier_num: 120,
        multiplier_den: nz32(100),
        low: limits(2048, 6144),
        high: limits(2048, 2500),
        auto: limits(2048, 2500),
    };

    const GPT_6: ImageFormula = ImageFormula::Patch {
        patch_size: nz32(32),
        multiplier_num: 120,
        multiplier_den: nz32(100),
        low: limits(512, 0),
        high: limits(65_535, 2500),
        auto: limits(65_535, 0),
    };

    const PATCHES_1536: ImageFormula = ImageFormula::Patch {
        patch_size: nz32(32),
        multiplier_num: 1,
        multiplier_den: nz32(1),
        low: limits(0, 1536),
        high: limits(0, 1536),
        auto: limits(0, 1536),
    };

    const ANTHROPIC_STANDARD: ImageFormula = ImageFormula::AnthropicPatch {
        patch_size: nz32(28),
        max_edge: nz32(1568),
        max_patches: nz32(1568),
    };

    const ANTHROPIC_HIGH: ImageFormula = ImageFormula::AnthropicPatch {
        patch_size: nz32(28),
        max_edge: nz32(2576),
        max_patches: nz32(4784),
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

    // The first three high-detail GPT-6 cases are the worked examples in OpenAI's docs.
    #[rstest]
    #[case(GPT_6, 1024, 1024, ImageDetail::High, 1229)]
    #[case(GPT_6, 2048, 2048, ImageDetail::High, 3000)]
    #[case(GPT_6, 4096, 512, ImageDetail::High, 2458)]
    #[case(GPT_6, 1024, 1024, ImageDetail::Low, 308)]
    #[case(GPT_6, 3840, 2160, ImageDetail::Auto, 9792)]
    #[case(GPT_5_4, 1920, 1080, ImageDetail::High, 2448)]
    #[case(GPT_5_4, 2048, 2048, ImageDetail::High, 3000)]
    #[case(GPT_5_4, 2048, 2048, ImageDetail::Low, 4916)]
    fn openai_patches(
        #[case] formula: ImageFormula,
        #[case] width: u32,
        #[case] height: u32,
        #[case] detail: ImageDetail,
        #[case] expected: usize,
    ) {
        let got = count_image_formula(formula, image(width, height).with_detail(detail));
        assert_eq!(got, expected);
    }

    // The table and the A4 example in Anthropic's docs.
    #[rstest]
    #[case(200, 200, 64, 64)]
    #[case(1000, 1000, 1296, 1296)]
    #[case(1092, 1092, 1521, 1521)]
    #[case(1920, 1080, 1560, 2691)]
    #[case(2000, 1500, 1564, 3888)]
    #[case(3840, 2160, 1560, 4784)]
    #[case(1075, 1520, 33 * 47, 2145)]
    fn anthropic_tiers(
        #[case] width: u32,
        #[case] height: u32,
        #[case] standard: usize,
        #[case] high: usize,
    ) {
        for (w, h) in [(width, height), (height, width)] {
            assert_eq!(
                count_image_formula(ANTHROPIC_STANDARD, image(w, h)),
                standard
            );
            assert_eq!(count_image_formula(ANTHROPIC_HIGH, image(w, h)), high);
        }
    }

    #[rstest]
    fn fixed_cost_depends_only_on_detail() {
        let formula = ImageFormula::Fixed {
            tokens: 1120,
            low_tokens: 280,
        };
        assert_eq!(count_image_formula(formula, image(4096, 1)), 1120);
        let low = image(4096, 1).with_detail(ImageDetail::Low);
        assert_eq!(count_image_formula(formula, low), 280);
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

    #[test]
    fn chunked_audio_rounds_up_and_adds_overhead_once() {
        let formula = AudioFormula::Chunked {
            chunk_ms: nz64(1000),
            tokens_per_chunk: 10,
            overhead: 2,
        };
        assert_eq!(count_audio_formula(formula, AudioInput::from_ms(1000)), 12);
        assert_eq!(count_audio_formula(formula, AudioInput::from_ms(1001)), 22);
    }

    // The patch and pixel limits bind at every size a header can claim.
    #[rstest]
    #[case(65_535, 65_535)]
    #[case(65_537, 65_537)]
    #[case(1 << 24, 1 << 24)]
    #[case(u32::MAX, u32::MAX)]
    fn huge_squares_shrink_to_the_limit(#[case] width: u32, #[case] height: u32) {
        assert_eq!(
            count_image_formula(PATCHES_1536, image(width, height)),
            39 * 39
        );
        assert_eq!(
            count_image_formula(ANTHROPIC_STANDARD, image(width, height)),
            39 * 39
        );
    }

    #[rstest]
    #[case(u32::MAX, 1)]
    #[case(1, u32::MAX)]
    #[case(u32::MAX, u32::MAX)]
    fn extreme_sizes_stay_in_range(#[case] width: u32, #[case] height: u32) {
        let input = image(width, height);
        assert!((1..=1536).contains(&count_image_formula(PATCHES_1536, input)));
        assert!((1..=1568).contains(&count_image_formula(ANTHROPIC_STANDARD, input)));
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
