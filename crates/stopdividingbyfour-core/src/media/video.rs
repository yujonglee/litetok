//! Provider video rules. Keep temporal sampling separate from the spatial
//! grid, since some APIs accept both video files and preselected frames.

use super::{
    round_half_even, saturate, MediaError, Size, VideoFormula, VideoInput, VideoResolution,
};
use core::num::NonZeroU32;

use MediaError::InvalidVideo;

const FRAMES_REQUIRED: MediaError = InvalidVideo("provide the actual sampled frame count");
const DIMENSIONS_REQUIRED: MediaError = InvalidVideo("provide positive video width and height");
const INVALID_SAMPLING: MediaError =
    InvalidVideo("unsupported frame rate or frame count for video model");
const TOO_LONG: MediaError = InvalidVideo("video exceeds the supported duration for this estimate");

impl VideoInput {
    fn size(self) -> Result<Size, MediaError> {
        let (w, h) = self.dimensions.ok_or(DIMENSIONS_REQUIRED)?;
        Ok(Size {
            w: w.into(),
            h: h.into(),
        })
    }

    fn samples(self) -> Result<u128, MediaError> {
        self.sampled_frames.map(u128::from).ok_or(FRAMES_REQUIRED)
    }

    fn rate(self, default: u16, min: u16, max: u16) -> Result<u128, MediaError> {
        let fps = self.milli_fps.unwrap_or(default);
        if !(min..=max).contains(&fps) {
            return Err(INVALID_SAMPLING);
        }
        Ok(fps.into())
    }

    fn sampled(self, rate: u128) -> u128 {
        let frames = (u128::from(self.duration_ms) * rate).div_ceil(1_000_000);
        self.source_frames.map_or(frames, |n| frames.min(n.into()))
    }

    fn audio(self, rate: u32) -> u128 {
        if self.include_audio {
            (u128::from(self.duration_ms) * u128::from(rate)).div_ceil(1000)
        } else {
            0
        }
    }
}

struct Accepts {
    resolution: bool,
    sampled: bool,
    source: bool,
}

const fn accepts(formula: VideoFormula) -> Accepts {
    use VideoFormula::*;
    match formula {
        Static { .. } => Accepts {
            resolution: true,
            sampled: false,
            source: true,
        },
        MiMo => Accepts {
            resolution: true,
            sampled: false,
            source: false,
        },
        OpenAiRead | Frames { .. } | Grid { .. } | Gemma => Accepts {
            resolution: false,
            sampled: true,
            source: false,
        },
        Voyage | Jina | Qwen { .. } | QwenOmni { .. } => Accepts {
            resolution: false,
            sampled: true,
            source: true,
        },
        Seed { .. } | GeminiEmbedding { .. } => Accepts {
            resolution: false,
            sampled: false,
            source: true,
        },
        Nova { .. } | Perceptron | Marengo => Accepts {
            resolution: false,
            sampled: false,
            source: false,
        },
    }
}

/// Estimates one clip, one tool read, or a processor's selected frames.
/// Incomplete metadata and unsupported overrides are errors.
pub fn count_video_formula(formula: VideoFormula, input: VideoInput) -> Result<usize, MediaError> {
    use VideoFormula::*;
    if matches!(input.dimensions, Some((0, _) | (_, 0))) {
        return Err(DIMENSIONS_REQUIRED);
    }
    if input.sampled_frames == Some(0)
        || input.source_frames == Some(0)
        || (input.sampled_frames.is_some()
            && (input.milli_fps.is_some() || input.source_frames.is_some()))
    {
        return Err(INVALID_SAMPLING);
    }
    let accepted = accepts(formula);
    if input.resolution != VideoResolution::Default && !accepted.resolution {
        return Err(InvalidVideo("video model requires default resolution"));
    }
    if input.sampled_frames.is_some() && !accepted.sampled {
        return Err(INVALID_SAMPLING);
    }
    if input.source_frames.is_some() && !accepted.source {
        return Err(INVALID_SAMPLING);
    }
    let ms = u128::from(input.duration_ms);
    let tokens = match formula {
        Static {
            default_tokens,
            low_tokens,
            medium_tokens,
            high_tokens,
            timestamp_tokens,
            audio_tokens_per_second,
        } => {
            let budget = match input.resolution {
                VideoResolution::Default => default_tokens,
                VideoResolution::Low => low_tokens,
                VideoResolution::Medium => medium_tokens,
                VideoResolution::High => high_tokens,
            };
            let frames = input.sampled(input.rate(1000, 1, 24000)?);
            frames * (u128::from(budget) + u128::from(timestamp_tokens))
                + input.audio(audio_tokens_per_second)
        }
        Nova {
            max_frames,
            resample,
        } => {
            if !resample && ms > u128::from(max_frames) * 1000 {
                return Err(TOO_LONG);
            }
            input
                .sampled(input.rate(1000, 1000, 1000)?)
                .min(max_frames.into())
                * 288
        }
        MiMo => mimo(input)?,
        Qwen {
            max_frames,
            max_seconds,
            pixel_budget,
        } => {
            if ms > u128::from(max_seconds) * 1000 || (ms < 2000 && input.sampled_frames.is_none())
            {
                return Err(InvalidVideo("unsupported Qwen clip duration"));
            }
            let frames = qwen_samples(input, input.rate(2000, 100, 10000)?, 4, max_frames)?;
            qwen_grid(input, frames, pixel_budget)?
        }
        QwenOmni {
            max_frames,
            max_seconds,
            budget,
            audio_milli_rate,
        } => {
            if ms > u128::from(max_seconds) * 1000 {
                return Err(TOO_LONG);
            }
            let frames = qwen_samples(input, input.rate(2000, 2000, 2000)?, 2, max_frames)?;
            let mut tokens = qwen_grid(input, frames, budget)?;
            if input.include_audio && ms > 0 {
                tokens += (ms.max(1000) * u128::from(audio_milli_rate)).div_ceil(1_000_000);
            }
            tokens
        }
        OpenAiRead => {
            let frames = input.samples()?;
            let patches = input.size()?.cells(NonZeroU32::new(32).unwrap());
            if frames > 16384 || patches > 30000 {
                return Err(InvalidVideo("video read exceeds the frame or patch limit"));
            }
            frames * (u128::from(patches) * 6).div_ceil(5) + input.audio(20)
        }
        Jina => {
            if input.milli_fps.is_some() {
                return Err(INVALID_SAMPLING);
            }
            let size = input.size()?;
            let frames = match input.source_frames {
                Some(source) => u128::from(source.min(32)),
                None => input.samples()?,
            };
            if frames < 2 || size.long() > 200 * size.short() {
                return Err(InvalidVideo(
                    "Jina requires two frames and aspect ratio up to 200",
                ));
            }
            let pairs = frames.div_ceil(2);
            let size = size.ensure_min_side(NonZeroU32::new(32).unwrap());
            pairs * video_cells(size, 256, 12544, 2 * pairs)
        }
        Voyage => {
            let size = input.size()?;
            let frames = match (
                input.sampled_frames.or(input.source_frames),
                input.milli_fps,
            ) {
                (Some(n), None) => u128::from(n),
                (None, Some(rate)) => ms * u128::from(rate) / 1_000_000,
                _ => {
                    return Err(InvalidVideo(
                        "provide submitted frame count or submitted FPS for Voyage",
                    ))
                }
            };
            if frames < 2 {
                return Err(INVALID_SAMPLING);
            }
            let pixels = (size.w * size.h).clamp(50000, 2000000);
            (frames / 2 * 2) * u128::from(pixels) / 1120
        }
        GeminiEmbedding { cloud } => {
            if cloud {
                let frames = input.sampled(input.rate(1000, 1, 24000)?);
                if frames > 120 {
                    return Err(TOO_LONG);
                }
                frames * 66 + input.audio(35)
            } else {
                if ms > 120000 {
                    return Err(TOO_LONG);
                }
                input.sampled(input.rate(1000, 1000, 1000)?).min(32) * 66
            }
        }
        Perceptron => {
            input.rate(2000, 2000, 2000)?;
            let size = input.size()?;
            if ms == 0 {
                return Ok(0);
            }
            let pairs = ((ms + 500) / 1000).clamp(1, 128);
            let cells = size.cells(NonZeroU32::new(32).unwrap());
            let budget = (16384 / pairs) as u64;
            if cells <= budget {
                pairs * u128::from(cells)
            } else {
                let (w, h) = size.budget_grid(budget);
                pairs * u128::from(w * h)
            }
        }
        Marengo => {
            if input.milli_fps.is_some() {
                return Err(INVALID_SAMPLING);
            }
            // Round each stream to the nearest token as in the pricing calculator.
            let hourly = |tokens: u128| (ms * tokens + 1_800_000) / 3_600_000;
            hourly(8_000_000)
                + if input.include_audio {
                    hourly(4_000_000)
                } else {
                    0
                }
        }
        Seed { audio } => {
            let fps = input.rate(1000, 200, 5000)?;
            if ms == 0 {
                return Err(INVALID_SAMPLING);
            }
            let frames = input.sampled(fps).clamp(16, 1280);
            let available = input
                .source_frames
                .ok_or(InvalidVideo("provide source frames for Seed sampling"))?;
            let frames = frames.min(u128::from(available));
            let size = input.size()?;
            let per_frame = (size.w * size.h).div_ceil(42 * 42).clamp(64, 384);
            (frames * u128::from(per_frame)).min(81920)
                + if audio && input.include_audio {
                    ms.div_ceil(160)
                } else {
                    0
                }
        }
        Frames {
            per_frame,
            overhead,
        } => input.samples()? * u128::from(per_frame) + u128::from(overhead),
        Grid {
            side,
            temporal,
            row_separator,
        } => {
            let size = input.size()?;
            let side = u64::from(side.get());
            if size.w % side != 0 || size.h % side != 0 {
                return Err(InvalidVideo(
                    "use processed frame dimensions aligned to the model grid",
                ));
            }
            let groups = input.samples()?.div_ceil(u128::from(temporal.get()));
            groups
                * u128::from(size.w / side + u64::from(row_separator))
                * u128::from(size.h / side)
        }
        Gemma => {
            let (w, h) = input.size()?.budget_grid(70);
            input.samples()? * u128::from(w * h)
        }
    };
    Ok(saturate(tokens))
}

fn mimo(input: VideoInput) -> Result<u128, MediaError> {
    let fps = input.rate(2000, 100, 10000)?;
    let cap = match input.resolution {
        VideoResolution::Default => 300,
        VideoResolution::High => 8192,
        _ => {
            return Err(InvalidVideo(
                "MiMo supports default or high (max) resolution",
            ))
        }
    };
    let size = input.size()?.ensure_min_side(NonZeroU32::new(32).unwrap());
    if input.duration_ms == 0 {
        return Ok(0);
    }
    let pairs = (u128::from(input.duration_ms) * fps)
        .div_ceil(2_000_000)
        .clamp(1, 1024);
    let cells = video_cells(size, 8 * pairs, 131072.min(cap * pairs), pairs);
    let timestamp = if fps > 2000 { 5 } else { 3 };
    let mut tokens = pairs * (cells + timestamp + 2) + 2;
    if input.include_audio {
        tokens += (u128::from(input.duration_ms) / 10 + 1).div_ceil(16) + 2;
    }
    Ok(tokens)
}

/// Alibaba's file estimator drops the fractional last second when it is
/// no longer than one sample interval. Native rate = source frames / duration.
fn qwen_samples(
    input: VideoInput,
    rate: u128,
    minimum: u128,
    maximum: u32,
) -> Result<u128, MediaError> {
    let frames = if let Some(frames) = input.sampled_frames {
        if u128::from(frames) < minimum {
            return Err(INVALID_SAMPLING);
        }
        u128::from(frames)
    } else {
        let source = u128::from(input.source_frames.ok_or(InvalidVideo(
            "provide source frames or preselected frames for Qwen",
        ))?);
        let ms = u128::from(input.duration_ms);
        if ms == 0 {
            return Err(INVALID_SAMPLING);
        }
        let available = if (ms % 1000) * rate > 1_000_000 {
            source
        } else {
            (source * (ms / 1000 * 1000)).div_ceil(ms)
        };
        let requested = available * ms * rate / (source * 1_000_000);
        let cap = source.min(maximum.into()) / 2 * 2;
        requested.max(minimum).min(cap).min(available)
    };
    if !(2..=u128::from(maximum)).contains(&frames) {
        return Err(INVALID_SAMPLING);
    }
    Ok(frames)
}

fn qwen_grid(input: VideoInput, frames: u128, budget: u32) -> Result<u128, MediaError> {
    let size = input.size()?;
    if size.long() > 200 * size.short() {
        return Err(InvalidVideo("Qwen video aspect ratio exceeds 200"));
    }
    // DashScope defaults to 64–640 cells per frame. The reference calculator
    // reserves at least 105% of the minimum for the upper limit.
    let max = (u128::from(budget) * 2).clamp(64 * 105 * frames / 100, 640 * frames);
    Ok(frames.div_ceil(2) * video_cells(size, 64 * frames, max, frames) + 2)
}

/// Smart resize on a 32px grid. Keep the limits as totals across the clip
/// because truncating a fractional per-frame budget can lose an entire row.
fn video_cells(size: Size, min: u128, max: u128, groups: u128) -> u128 {
    let rounded = |side| u128::from(round_half_even(side, 32).max(1));
    let cells = rounded(size.w) * rounded(size.h);
    let axis = |width: u64, height: u64| {
        let width = u128::from(width);
        let height = u128::from(height);
        if cells * groups > max {
            (max * width / (groups * height)).isqrt().max(1)
        } else {
            // Round up when enlarging to the minimum area.
            1 + ((min * width - 1) / (groups * height)).isqrt()
        }
    };
    if (min..=max).contains(&(cells * groups)) {
        cells
    } else {
        axis(size.w, size.h) * axis(size.h, size.w)
    }
}
