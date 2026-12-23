//! Analytical media token-counting formulas and (with `catalog`) their TOML manifests.

use core::num::{NonZeroU32, NonZeroU64, NonZeroU8};
#[cfg(feature = "catalog")]
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[cfg(feature = "wire")]
use serde::{Deserialize, Serialize};

#[cfg(feature = "catalog")]
use crate::{
    Audio, AudioSpecId, Error, Image, ImageSpecId, ModelId, ModelResolver, Result, Video,
    VideoSpecId,
};

/// Deterministic analytical formula for image token counts.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "wire", derive(Deserialize, Serialize))]
#[cfg_attr(
    feature = "wire",
    serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)
)]
pub enum ImageFormula {
    /// OpenAI tile-based pricing (e.g. GPT-4o 85/170, GPT-5 70/140).
    ///
    /// Low detail returns `low_tokens`. High/auto detail scales to fit `max_dim`, then scales the
    /// shortest side to at most `short_side`, tiles into `tile_size × tile_size` crops, and returns
    /// `base_tokens + tiles * tile_tokens`.
    OpenAiTile {
        low_tokens: u32,
        base_tokens: u32,
        tile_tokens: u32,
        max_dim: NonZeroU32,
        short_side: NonZeroU32,
        tile_size: NonZeroU32,
    },
    /// OpenAI patch-based pricing.
    ///
    /// Resizes to the limits of the requested detail level, counts the `patch_size × patch_size`
    /// patches that cover the image, then multiplies by `multiplier_num / multiplier_den`
    /// (ceiling).
    Patch {
        patch_size: NonZeroU32,
        multiplier_num: u32,
        multiplier_den: NonZeroU32,
        low: PatchLimits,
        high: PatchLimits,
        auto: PatchLimits,
    },
    /// Anthropic and Mistral: one token per `patch_size × patch_size` patch, after resizing to the
    /// largest size whose patches fit both `max_edge` pixels per side and `max_patches` in total.
    AnthropicPatch {
        patch_size: NonZeroU32,
        max_edge: NonZeroU32,
        max_patches: NonZeroU32,
    },
    /// Qwen smart resize. Round to merged patches, scaling up or down only outside the budget.
    SmartResize {
        patch_size: NonZeroU32,
        min_patches: NonZeroU32,
        max_patches: NonZeroU32,
        small_side: SmallSide,
        /// Learned visual embeddings at the end of each row and around the entire image.
        #[cfg_attr(feature = "wire", serde(default))]
        row_tokens: u32,
        #[cfg_attr(feature = "wire", serde(default))]
        boundary_tokens: u32,
    },
    /// Inkling always adds a column after the last complete patch, even on an exact multiple.
    Inkling { patch_size: NonZeroU32 },
    /// DeepSeek V4.1 groups 3×3 patches and budgets 1024 positions including rows and boundaries.
    DeepSeekV41 {
        min_pixels: NonZeroU32,
        low_max_dim: Option<NonZeroU32>,
    },
    /// Nemotron rounds the encoder grid to even dimensions before 2×2 pixel shuffle.
    NemotronGrid {
        patch_size: NonZeroU32,
        min_patches: NonZeroU32,
        max_patches: NonZeroU32,
    },
    /// Phi-4 counts unpadded local patches, one separator per row and a global view.
    Phi4Tile {
        tile_size: NonZeroU32,
        max_tiles: NonZeroU8,
        patch_size: NonZeroU32,
    },
    /// InternVL chooses the canvas with the closest aspect ratio and adds a thumbnail for multiple tiles.
    AspectTile {
        tile_size: NonZeroU32,
        max_tiles: NonZeroU8,
        tile_tokens: NonZeroU32,
    },
    /// Liquid counts the smart-resized thumbnail and splits large images into additional tiles.
    LiquidTile {
        patch_size: NonZeroU32,
        min_patches: NonZeroU32,
        max_patches: NonZeroU32,
        tile_size: NonZeroU32,
        max_tiles: NonZeroU8,
    },
    /// Gemini 1.5 and 2.0 estimate crop size from two thirds of the shorter side.
    GeminiCrop {
        max_dim: NonZeroU32,
        small_threshold: NonZeroU32,
        min_crop: NonZeroU32,
        max_crop: NonZeroU32,
        crop_tokens: NonZeroU32,
    },
    /// Kimi counts unmerged patches to choose the scale, then pads to 2×2 patch groups.
    MoonVit {
        patch_size: NonZeroU32,
        max_edge: NonZeroU32,
        max_patches: NonZeroU32,
    },
    /// Fill a fixed patch budget at the original aspect ratio, rounding both axes down (Gemma 4).
    BudgetGrid {
        patch_size: NonZeroU32,
        max_patches: NonZeroU32,
    },
    /// Gemini tile-based pricing: `small_tokens` if both edges `<= small_threshold`, otherwise
    /// `ceil(w / tile_size) * ceil(h / tile_size) * tile_tokens`.
    GeminiTile {
        small_threshold: u32,
        small_tokens: u32,
        tile_size: NonZeroU32,
        tile_tokens: u32,
    },
    /// Cohere Chat uses only the preview tile for low detail and small automatic images.
    CohereTile {
        auto_threshold: NonZeroU32,
        max_dim: NonZeroU32,
        short_side: NonZeroU32,
        tile_size: NonZeroU32,
        tile_tokens: NonZeroU32,
    },
    /// Llama 4 and Command A+ select a tiled canvas, adding one global view when an image spans several tiles.
    BestFitTile {
        tile_size: NonZeroU32,
        max_tiles: NonZeroU8,
        tile_tokens: NonZeroU32,
        #[cfg_attr(feature = "wire", serde(default))]
        boundary_tokens: u32,
    },
    /// Count full groups of pixels after applying the provider's area bounds.
    PixelArea {
        min_pixels: NonZeroU32,
        max_pixels: NonZeroU32,
        pixels_per_token: NonZeroU32,
    },
    /// Constant token cost regardless of dimensions. Low detail returns `low_tokens`.
    Fixed { tokens: u32, low_tokens: u32 },
}

/// How [`ImageFormula::SmartResize`] handles dimensions smaller than a merged patch.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(
    feature = "wire",
    derive(Deserialize, Serialize),
    serde(rename_all = "snake_case")
)]
pub enum SmallSide {
    /// Allow rounding to zero to trigger the minimum area rule (Qwen).
    Round,
    /// First enlarge both sides proportionally until the short side fills a patch (GLM).
    Scale,
    /// Round each side to at least one patch (MiniMax).
    Clamp,
}

/// Resizing limits of one detail level in [`ImageFormula::Patch`]. An absent limit does not apply.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "wire", derive(Deserialize, Serialize))]
#[cfg_attr(feature = "wire", serde(deny_unknown_fields))]
pub struct PatchLimits {
    /// Longest side in pixels.
    pub max_dim: Option<NonZeroU32>,
    /// Patches that cover the image, before the multiplier.
    pub max_patches: Option<NonZeroU32>,
}

/// Local video processing rule. The downloadable v1 schema has no video capability.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(
    feature = "catalog",
    derive(Deserialize),
    serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)
)]
pub enum VideoFormula {
    /// Fixed per-frame budgets, timestamps and optional soundtrack.
    Static {
        default_tokens: u32,
        low_tokens: u32,
        medium_tokens: u32,
        high_tokens: u32,
        timestamp_tokens: u32,
        audio_tokens_per_second: u32,
    },
    /// One frame per second until the cap. Only v1 Lite/Pro spread frames across longer clips.
    Nova {
        max_frames: u32,
        resample: bool,
    },
    MiMo,
    Qwen {
        max_frames: u32,
        max_seconds: u32,
        pixel_budget: u32,
    },
    QwenOmni {
        max_frames: u32,
        max_seconds: u32,
        budget: u32,
        audio_milli_rate: u32,
    },
    OpenAiRead,
    Voyage,
    /// Jina Omni file sampling or an explicit array of input frames.
    Jina,
    GeminiEmbedding {
        cloud: bool,
    },
    Perceptron,
    Seed {
        audio: bool,
    },
    /// Twelve Labs embedding calculator, with separate video and audio rates.
    Marengo,
    /// Visual positions in an explicitly sampled, fixed-grid frame sequence.
    Frames {
        per_frame: u32,
        overhead: u32,
    },
    /// Spatial grid of a processed frame, pooled in groups of temporal frames.
    Grid {
        side: NonZeroU32,
        temporal: NonZeroU32,
        row_separator: bool,
    },
    Gemma,
}

/// Deterministic analytical formula for audio token counts.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "wire", derive(Deserialize, Serialize))]
#[cfg_attr(
    feature = "wire",
    serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)
)]
pub enum AudioFormula {
    /// Linear rate: `max(min_tokens, ceil(duration_ms * tokens_num / tokens_den_ms)) + overhead`
    /// (0 when `duration_ms == 0` unless `overhead > 0`).
    LinearRate {
        tokens_num: u64,
        tokens_den_ms: NonZeroU64,
        #[cfg_attr(feature = "wire", serde(default))]
        min_tokens: u32,
        #[cfg_attr(feature = "wire", serde(default))]
        overhead: u32,
    },
    /// Fixed-window chunking: `ceil(duration_ms / chunk_ms) * tokens_per_chunk + overhead`.
    Chunked {
        chunk_ms: NonZeroU64,
        tokens_per_chunk: u32,
        #[cfg_attr(feature = "wire", serde(default))]
        overhead: u32,
    },
}

#[cfg(feature = "catalog")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MediaManifest<F> {
    #[allow(dead_code)]
    reference: Option<String>,
    #[allow(dead_code)]
    note: Option<String>,
    formula: F,
    #[serde(default)]
    models: Vec<String>,
    #[serde(default)]
    prefixes: Vec<String>,
}

#[cfg(feature = "catalog")]
impl<F: serde::de::DeserializeOwned> MediaManifest<F> {
    fn read(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path).map_err(|source| Error::Io {
            path: path.to_owned(),
            source,
        })?;
        toml::from_str(&text).map_err(|source| Error::Toml {
            path: path.to_owned(),
            source,
        })
    }
}

#[cfg(feature = "catalog")]
fn insert_rules(
    path: &Path,
    rules: &mut BTreeMap<String, String>,
    keys: Vec<String>,
    spec: &str,
    invalid: &'static str,
    duplicate: &'static str,
) -> Result<()> {
    for key in keys {
        let reason = if ModelId::new(&key).is_none() {
            invalid
        } else if rules.insert(key, spec.to_owned()).is_some() {
            duplicate
        } else {
            continue;
        };
        return Err(Error::Manifest {
            path: path.to_owned(),
            reason,
        });
    }
    Ok(())
}

/// One registered image specification read from `media/image/<id>.toml`.
#[cfg(feature = "catalog")]
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ImageCatalogEntry {
    name: String,
    pub formula: ImageFormula,
}

#[cfg(feature = "catalog")]
impl ImageCatalogEntry {
    pub fn id(&self) -> ImageSpecId<'_> {
        ImageSpecId(&self.name)
    }
}

/// All image specifications and model-to-spec rules read from `media/image/*.toml`.
#[cfg(feature = "catalog")]
#[derive(Debug, Default)]
pub struct ImageCatalog {
    entries: BTreeMap<String, ImageCatalogEntry>,
    models: BTreeMap<String, String>,
    prefixes: BTreeMap<String, String>,
}

#[cfg(feature = "catalog")]
impl ImageCatalog {
    /// The image spec directory shipped with this crate: `media/image/`.
    pub fn bundled_dir() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/media/image"))
    }

    pub fn read(dir: &Path) -> Result<Self> {
        let mut catalog = Self::default();
        for path in toml_files(dir)? {
            catalog.insert(&path)?;
        }
        Ok(catalog)
    }

    fn insert(&mut self, path: &Path) -> Result<()> {
        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(ImageSpecId::new)
            .ok_or_else(|| Error::InvalidId {
                path: path.to_owned(),
            })?;
        let manifest = MediaManifest::read(path)?;
        insert_rules(
            path,
            &mut self.models,
            manifest.models,
            id.as_str(),
            "invalid model ID",
            "duplicate model ID in image catalog",
        )?;
        insert_rules(
            path,
            &mut self.prefixes,
            manifest.prefixes,
            id.as_str(),
            "invalid model prefix",
            "duplicate model prefix in image catalog",
        )?;
        let entry = ImageCatalogEntry {
            name: id.as_str().to_owned(),
            formula: manifest.formula,
        };
        if self.entries.insert(entry.name.clone(), entry).is_some() {
            return Err(Error::Manifest {
                path: path.to_owned(),
                reason: "duplicate image spec ID",
            });
        }
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&ImageCatalogEntry> {
        self.entries.get(id)
    }

    pub fn entries(&self) -> impl Iterator<Item = &ImageCatalogEntry> {
        self.entries.values()
    }

    pub fn models(&self) -> impl Iterator<Item = (&str, ImageSpecId<'_>)> {
        self.models
            .iter()
            .map(|(model, spec)| (model.as_str(), ImageSpecId(spec)))
    }

    pub fn prefixes(&self) -> impl Iterator<Item = (&str, ImageSpecId<'_>)> {
        self.prefixes
            .iter()
            .map(|(prefix, spec)| (prefix.as_str(), ImageSpecId(spec)))
    }
}

#[cfg(feature = "catalog")]
impl ModelResolver<Image> for ImageCatalog {
    fn exact(&self, model: &str) -> Option<ImageSpecId<'_>> {
        self.models.get(model).map(|spec| ImageSpecId(spec))
    }

    fn prefixes(&self) -> impl Iterator<Item = (&str, ImageSpecId<'_>)> {
        self.prefixes
            .iter()
            .map(|(prefix, spec)| (prefix.as_str(), ImageSpecId(spec)))
    }
}

/// One registered audio specification read from `media/audio/<id>.toml`.
#[cfg(feature = "catalog")]
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioCatalogEntry {
    name: String,
    pub formula: AudioFormula,
}

#[cfg(feature = "catalog")]
impl AudioCatalogEntry {
    pub fn id(&self) -> AudioSpecId<'_> {
        AudioSpecId(&self.name)
    }
}

/// All audio specifications and model-to-spec rules read from `media/audio/*.toml`.
#[cfg(feature = "catalog")]
#[derive(Debug, Default)]
pub struct AudioCatalog {
    entries: BTreeMap<String, AudioCatalogEntry>,
    models: BTreeMap<String, String>,
    prefixes: BTreeMap<String, String>,
}

#[cfg(feature = "catalog")]
impl AudioCatalog {
    /// The audio spec directory shipped with this crate: `media/audio/`.
    pub fn bundled_dir() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/media/audio"))
    }

    pub fn read(dir: &Path) -> Result<Self> {
        let mut catalog = Self::default();
        for path in toml_files(dir)? {
            catalog.insert(&path)?;
        }
        Ok(catalog)
    }

    fn insert(&mut self, path: &Path) -> Result<()> {
        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(AudioSpecId::new)
            .ok_or_else(|| Error::InvalidId {
                path: path.to_owned(),
            })?;
        let manifest = MediaManifest::read(path)?;
        insert_rules(
            path,
            &mut self.models,
            manifest.models,
            id.as_str(),
            "invalid model ID",
            "duplicate model ID in audio catalog",
        )?;
        insert_rules(
            path,
            &mut self.prefixes,
            manifest.prefixes,
            id.as_str(),
            "invalid model prefix",
            "duplicate model prefix in audio catalog",
        )?;
        let entry = AudioCatalogEntry {
            name: id.as_str().to_owned(),
            formula: manifest.formula,
        };
        if self.entries.insert(entry.name.clone(), entry).is_some() {
            return Err(Error::Manifest {
                path: path.to_owned(),
                reason: "duplicate audio spec ID",
            });
        }
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&AudioCatalogEntry> {
        self.entries.get(id)
    }

    pub fn entries(&self) -> impl Iterator<Item = &AudioCatalogEntry> {
        self.entries.values()
    }

    pub fn models(&self) -> impl Iterator<Item = (&str, AudioSpecId<'_>)> {
        self.models
            .iter()
            .map(|(model, spec)| (model.as_str(), AudioSpecId(spec)))
    }

    pub fn prefixes(&self) -> impl Iterator<Item = (&str, AudioSpecId<'_>)> {
        self.prefixes
            .iter()
            .map(|(prefix, spec)| (prefix.as_str(), AudioSpecId(spec)))
    }
}

#[cfg(feature = "catalog")]
impl ModelResolver<Audio> for AudioCatalog {
    fn exact(&self, model: &str) -> Option<AudioSpecId<'_>> {
        self.models.get(model).map(|spec| AudioSpecId(spec))
    }

    fn prefixes(&self) -> impl Iterator<Item = (&str, AudioSpecId<'_>)> {
        self.prefixes
            .iter()
            .map(|(prefix, spec)| (prefix.as_str(), AudioSpecId(spec)))
    }
}

/// One registered video specification read from `media/video/<id>.toml`.
#[cfg(feature = "catalog")]
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoCatalogEntry {
    name: String,
    pub formula: VideoFormula,
}

#[cfg(feature = "catalog")]
impl VideoCatalogEntry {
    pub fn id(&self) -> VideoSpecId<'_> {
        VideoSpecId(&self.name)
    }
}

/// All video specifications and model-to-spec rules read from `media/video/*.toml`.
#[cfg(feature = "catalog")]
#[derive(Debug, Default)]
pub struct VideoCatalog {
    entries: BTreeMap<String, VideoCatalogEntry>,
    models: BTreeMap<String, String>,
    prefixes: BTreeMap<String, String>,
}

#[cfg(feature = "catalog")]
impl VideoCatalog {
    /// The video spec directory shipped with this crate: `media/video/`.
    pub fn bundled_dir() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/media/video"))
    }

    pub fn read(dir: &Path) -> Result<Self> {
        let mut catalog = Self::default();
        for path in toml_files(dir)? {
            catalog.insert(&path)?;
        }
        Ok(catalog)
    }

    fn insert(&mut self, path: &Path) -> Result<()> {
        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(VideoSpecId::new)
            .ok_or_else(|| Error::InvalidId {
                path: path.to_owned(),
            })?;
        let manifest = MediaManifest::read(path)?;
        insert_rules(
            path,
            &mut self.models,
            manifest.models,
            id.as_str(),
            "invalid model ID",
            "duplicate model ID in video catalog",
        )?;
        insert_rules(
            path,
            &mut self.prefixes,
            manifest.prefixes,
            id.as_str(),
            "invalid model prefix",
            "duplicate model prefix in video catalog",
        )?;
        let entry = VideoCatalogEntry {
            name: id.as_str().to_owned(),
            formula: manifest.formula,
        };
        if self.entries.insert(entry.name.clone(), entry).is_some() {
            return Err(Error::Manifest {
                path: path.to_owned(),
                reason: "duplicate video spec ID",
            });
        }
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&VideoCatalogEntry> {
        self.entries.get(id)
    }

    pub fn entries(&self) -> impl Iterator<Item = &VideoCatalogEntry> {
        self.entries.values()
    }

    pub fn models(&self) -> impl Iterator<Item = (&str, VideoSpecId<'_>)> {
        self.models
            .iter()
            .map(|(model, spec)| (model.as_str(), VideoSpecId(spec)))
    }

    pub fn prefixes(&self) -> impl Iterator<Item = (&str, VideoSpecId<'_>)> {
        self.prefixes
            .iter()
            .map(|(prefix, spec)| (prefix.as_str(), VideoSpecId(spec)))
    }
}

#[cfg(feature = "catalog")]
impl ModelResolver<Video> for VideoCatalog {
    fn exact(&self, model: &str) -> Option<VideoSpecId<'_>> {
        self.models.get(model).map(|spec| VideoSpecId(spec))
    }

    fn prefixes(&self) -> impl Iterator<Item = (&str, VideoSpecId<'_>)> {
        self.prefixes
            .iter()
            .map(|(prefix, spec)| (prefix.as_str(), VideoSpecId(spec)))
    }
}

#[cfg(feature = "catalog")]
fn toml_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let io = |source| Error::Io {
        path: dir.to_owned(),
        source,
    };
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(io)?
        .map(|item| item.map(|e| e.path()).map_err(io))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    files.sort();
    Ok(files)
}

#[cfg(all(test, feature = "catalog"))]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn bundled_image_and_audio_catalogs_load_and_resolve() {
        let images = ImageCatalog::read(ImageCatalog::bundled_dir()).unwrap();
        for (model, spec) in [
            ("gpt-4o", "openai-tile-85-170"),
            ("gpt-4o-mini", "openai-tile-2833-5667"),
            ("ft:gpt-4o-mini:acme", "openai-tile-2833-5667"),
            ("ft:gpt-4.1:acme", "openai-tile-85-170"),
            ("ft:gpt-4.1-mini-2025-04-14:acme", "openai-patch-6144-x162"),
            ("ft:gpt-4.1-nano:acme", "openai-patch-1536-x246"),
            ("gpt-4o-mini:batch", "openai-tile-2833-5667"),
            ("gpt-4.1-mini:batch", "openai-patch-6144-x162"),
            ("o3", "openai-tile-75-150"),
            ("gpt-5", "openai-tile-70-140"),
            ("gpt-5.1", "openai-tile-70-140"),
            ("gpt-5-mini", "openai-patch-1536-x120"),
            ("gpt-5.2", "openai-patch-6144-x120"),
            ("gpt-4.1-mini", "openai-patch-6144-x162"),
            ("gpt-5.4-nano", "openai-patch-gpt-5.4"),
            ("gpt-5.5", "openai-patch-gpt-5.5"),
            ("gpt-5.6-sol", "openai-patch-gpt-5.6"),
            ("gpt-6-astra", "openai-patch-gpt-6"),
            ("claude-3-7-sonnet-20250219", "anthropic-patch-1568"),
            ("claude-haiku-4-5-20251001", "anthropic-patch-1568"),
            ("claude-opus-4-20250514", "anthropic-patch-1568"),
            ("claude-opus-4-6", "anthropic-patch-1568"),
            ("claude-opus-4-7", "anthropic-patch-4784"),
            ("claude-haiku-4.5", "anthropic-patch-1568"),
            ("claude-opus-4.1", "anthropic-patch-1568"),
            ("claude-opus-4.5", "anthropic-patch-1568"),
            ("claude-opus-4.6:batch", "anthropic-patch-1568"),
            ("claude-opus-4.7", "anthropic-patch-4784"),
            ("claude-opus-4.8", "anthropic-patch-4784"),
            ("claude-sonnet-4.5", "anthropic-patch-1568"),
            ("claude-sonnet-4.6", "anthropic-patch-1568"),
            ("claude-sonnet-5-5", "anthropic-patch-4784"),
            ("gemini-2.0-flash-exp", "gemini-crop-258"),
            ("gemini-2.5-flash", "gemini-tile-258"),
            ("gemini-3.1-pro-preview", "gemini-fixed-1120"),
            ("gemini-3-pro-image-20260528", "gemini-pro-image-560"),
            ("gemini-3.8-live-preview", "gemini-live-258"),
            ("gemini-3.1-flash-image-20260528", "gemini-flash-image-1120"),
            (
                "gemini-3.1-flash-lite-image:batch",
                "gemini-flash-image-1120",
            ),
            ("pixtral-large-latest", "mistral-patch-1024"),
        ] {
            let resolved = images.resolve(ModelId::new(model).unwrap());
            assert_eq!(resolved.map(|id| id.as_str()), Some(spec), "{model}");
        }

        let audio = AudioCatalog::read(AudioCatalog::bundled_dir()).unwrap();
        assert_eq!(
            audio
                .resolve(ModelId::new("gpt-4o-audio-preview").unwrap())
                .map(|id| id.as_str()),
            Some("openai-audio-10tps")
        );
        assert_eq!(
            audio
                .resolve(ModelId::new("gemini-2.5-flash").unwrap())
                .map(|id| id.as_str()),
            Some("gemini-audio-32tps")
        );
        assert_eq!(
            audio
                .resolve(ModelId::new("gemini-3-flash-preview").unwrap())
                .map(|id| id.as_str()),
            Some("gemini-audio-25tps")
        );
    }

    #[test]
    fn image_suffixes_do_not_fall_back_to_a_different_formula() {
        let images = ImageCatalog::read(ImageCatalog::bundled_dir()).unwrap();
        for (model, spec) in images.models() {
            // These original Claude 4 spellings can fall through to the newer generation.
            if model.contains('/')
                || matches!(
                    model,
                    "claude-opus-4"
                        | "claude-opus-4@20250514"
                        | "claude-sonnet-4@20250514"
                        | "claude-4-opus-20250514"
                        | "claude-4-sonnet-20250514"
                )
            {
                continue;
            }
            let variant = format!("{model}-x");
            if let Some(actual) = images.resolve(ModelId::new(&variant).unwrap()) {
                assert_eq!(actual, spec, "{variant}");
            }
        }
    }

    #[test]
    fn bare_image_ids_agree_with_vendor_ids_when_supported() {
        let images = ImageCatalog::read(ImageCatalog::bundled_dir()).unwrap();
        for (model, spec) in images.models() {
            let Some((_, bare)) = model.split_once('/') else {
                continue;
            };
            // The checkpoint uses a grid, while the bare ID uses Cohere Chat tiles.
            if model == "cohere/command-a-plus-05-2026" {
                continue;
            }
            if let Some(actual) = images.resolve(ModelId::new(bare).unwrap()) {
                assert_eq!(actual, spec, "{model}");
            }
        }
    }

    #[test]
    fn qualified_gemini_models_agree_with_bare_media_rules() {
        let images = ImageCatalog::read(ImageCatalog::bundled_dir()).unwrap();
        let audio = AudioCatalog::read(AudioCatalog::bundled_dir()).unwrap();
        let video = VideoCatalog::read(VideoCatalog::bundled_dir()).unwrap();
        let namespaces = ["google/", "models/", "publishers/google/models/"];
        let check = |model: &str, bare: &str| {
            let qualified = ModelId::new(model).unwrap();
            let base = ModelId::new(bare).unwrap();
            assert_eq!(images.resolve(qualified), images.resolve(base), "{model}");
            assert_eq!(audio.resolve(qualified), audio.resolve(base), "{model}");
            // Embedding video limits depend on the Developer API vs. Vertex AI.
            if bare == "gemini-embedding-2" {
                assert_eq!(video.resolve(qualified), None, "{model}");
            } else {
                assert_eq!(video.resolve(qualified), video.resolve(base), "{model}");
            }
        };
        // Check all namespaces for every bare Gemini video model.
        for (model, _) in video.models() {
            if model.starts_with("gemini-") && model != "gemini-embedding-2" {
                for ns in namespaces {
                    check(&format!("{ns}{model}"), model);
                }
            }
        }
        for (model, _) in images.models() {
            let Some(bare) = namespaces.iter().find_map(|ns| model.strip_prefix(ns)) else {
                continue;
            };
            if !bare.starts_with("gemini-") {
                continue;
            }
            // Gemini 2.5 batch IDs have their own image and audio rules and no video rule.
            // These dated image IDs exist only on Google.
            let bare = match bare.strip_suffix(":batch").unwrap_or(bare) {
                _ if bare.starts_with("gemini-2.5-") => bare,
                "gemini-helium-20261218" => "gemini-helium",
                "gemini-nano-banana-2.1-20261006" => "gemini-nano-banana-2.1",
                "gemini-nano-banana-3-20261208" => "gemini-nano-banana-3",
                id => id,
            };
            check(model, bare);
        }
    }

    #[rstest]
    #[case("type = \"gemini_tile\"\nsmall_threshold = 384\nsmall_tokens = 258\ntile_size = 0\ntile_tokens = 258")]
    #[case("type = \"anthropic_patch\"\npatch_size = 28\nmax_edge = 1568\nmax_patches = 0")]
    fn zero_limits_and_divisors_do_not_parse(#[case] manifest: &str) {
        let error = toml::from_str::<ImageFormula>(manifest).unwrap_err();
        assert!(error.to_string().contains("nonzero"), "{error}");
    }
}
