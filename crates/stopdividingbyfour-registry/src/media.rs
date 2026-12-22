//! Analytical media token-counting formulas and (with `catalog`) their TOML manifests.

#[cfg(feature = "catalog")]
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[cfg(feature = "catalog")]
use serde::{Deserialize, Serialize};

#[cfg(feature = "catalog")]
use crate::{Audio, AudioSpecId, Error, Image, ImageSpecId, ModelId, ModelResolver, Result};

/// Deterministic analytical formula for image token counts.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "catalog", derive(Deserialize, Serialize))]
#[cfg_attr(
    feature = "catalog",
    serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)
)]
pub enum ImageFormula {
    /// OpenAI tile-based pricing (e.g. GPT-4o 85/170, GPT-5.1 70/140).
    ///
    /// Low detail returns `low_tokens`. High/auto detail scales to fit `max_dim`, then scales the
    /// shortest side to at most `short_side`, tiles into `tile_size × tile_size` crops, and returns
    /// `base_tokens + tiles * tile_tokens`.
    OpenAiTile {
        low_tokens: u32,
        base_tokens: u32,
        tile_tokens: u32,
        max_dim: u32,
        short_side: u32,
        tile_size: u32,
    },
    /// Patch-based pricing (e.g. GPT-5.4 32×32 × 1.2, GPT-4.1-mini/nano).
    ///
    /// Counts `patch_size × patch_size` patches, scaling down proportionally if the grid exceeds
    /// `max_patches`, then multiplies by the exact rational `multiplier_num / multiplier_den`
    /// (ceiling) and adds `overhead`.
    Patch {
        patch_size: u32,
        max_patches: u32,
        multiplier_num: u32,
        multiplier_den: u32,
        #[cfg_attr(feature = "catalog", serde(default))]
        overhead: u32,
        #[cfg_attr(feature = "catalog", serde(default))]
        low_tokens: Option<u32>,
    },
    /// Anthropic pricing: scale to fit `max_long_edge` and `max_pixels`, then `ceil(w * h / divisor)`.
    Anthropic {
        max_long_edge: u32,
        max_pixels: u64,
        divisor: u32,
    },
    /// Gemini tile-based pricing: `small_tokens` if both edges `<= small_threshold`, otherwise
    /// `ceil(w / tile_size) * ceil(h / tile_size) * tile_tokens`.
    GeminiTile {
        small_threshold: u32,
        small_tokens: u32,
        tile_size: u32,
        tile_tokens: u32,
    },
    /// Constant token cost regardless of dimensions.
    Fixed { tokens: u32 },
}

/// Deterministic analytical formula for audio token counts.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "catalog", derive(Deserialize, Serialize))]
#[cfg_attr(
    feature = "catalog",
    serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)
)]
pub enum AudioFormula {
    /// Linear rate: `max(min_tokens, ceil(duration_ms * tokens_num / tokens_den_ms)) + overhead`
    /// (0 when `duration_ms == 0` unless `overhead > 0`).
    LinearRate {
        tokens_num: u64,
        tokens_den_ms: u64,
        #[cfg_attr(feature = "catalog", serde(default))]
        min_tokens: u32,
        #[cfg_attr(feature = "catalog", serde(default))]
        overhead: u32,
    },
    /// Fixed-window chunking: `ceil(duration_ms / chunk_ms) * tokens_per_chunk + overhead`.
    Chunked {
        chunk_ms: u64,
        tokens_per_chunk: u32,
        #[cfg_attr(feature = "catalog", serde(default))]
        overhead: u32,
    },
}

#[cfg(feature = "catalog")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageManifest {
    #[allow(dead_code)]
    reference: Option<String>,
    #[allow(dead_code)]
    note: Option<String>,
    formula: ImageFormula,
    #[serde(default)]
    models: Vec<String>,
    #[serde(default)]
    prefixes: Vec<String>,
}

#[cfg(feature = "catalog")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AudioManifest {
    #[allow(dead_code)]
    reference: Option<String>,
    #[allow(dead_code)]
    note: Option<String>,
    formula: AudioFormula,
    #[serde(default)]
    models: Vec<String>,
    #[serde(default)]
    prefixes: Vec<String>,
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
        let text = fs::read_to_string(path).map_err(|source| Error::Io {
            path: path.to_owned(),
            source,
        })?;
        let manifest: ImageManifest = toml::from_str(&text).map_err(|source| Error::Toml {
            path: path.to_owned(),
            source,
        })?;
        let invalid = |reason| Error::Manifest {
            path: path.to_owned(),
            reason,
        };
        validate_image_formula(&manifest.formula).map_err(invalid)?;
        for model in manifest.models {
            if ModelId::new(&model).is_none() {
                return Err(invalid("invalid model ID"));
            }
            if self.models.insert(model, id.as_str().to_owned()).is_some() {
                return Err(invalid("duplicate model ID in image catalog"));
            }
        }
        for prefix in manifest.prefixes {
            if ModelId::new(&prefix).is_none() {
                return Err(invalid("invalid model prefix"));
            }
            if self
                .prefixes
                .insert(prefix, id.as_str().to_owned())
                .is_some()
            {
                return Err(invalid("duplicate model prefix in image catalog"));
            }
        }
        let entry = ImageCatalogEntry {
            name: id.as_str().to_owned(),
            formula: manifest.formula,
        };
        if self.entries.insert(entry.name.clone(), entry).is_some() {
            return Err(invalid("duplicate image spec ID"));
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
        let text = fs::read_to_string(path).map_err(|source| Error::Io {
            path: path.to_owned(),
            source,
        })?;
        let manifest: AudioManifest = toml::from_str(&text).map_err(|source| Error::Toml {
            path: path.to_owned(),
            source,
        })?;
        let invalid = |reason| Error::Manifest {
            path: path.to_owned(),
            reason,
        };
        validate_audio_formula(&manifest.formula).map_err(invalid)?;
        for model in manifest.models {
            if ModelId::new(&model).is_none() {
                return Err(invalid("invalid model ID"));
            }
            if self.models.insert(model, id.as_str().to_owned()).is_some() {
                return Err(invalid("duplicate model ID in audio catalog"));
            }
        }
        for prefix in manifest.prefixes {
            if ModelId::new(&prefix).is_none() {
                return Err(invalid("invalid model prefix"));
            }
            if self
                .prefixes
                .insert(prefix, id.as_str().to_owned())
                .is_some()
            {
                return Err(invalid("duplicate model prefix in audio catalog"));
            }
        }
        let entry = AudioCatalogEntry {
            name: id.as_str().to_owned(),
            formula: manifest.formula,
        };
        if self.entries.insert(entry.name.clone(), entry).is_some() {
            return Err(invalid("duplicate audio spec ID"));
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

#[cfg(feature = "catalog")]
fn validate_image_formula(formula: &ImageFormula) -> std::result::Result<(), &'static str> {
    match *formula {
        ImageFormula::OpenAiTile {
            max_dim,
            short_side,
            tile_size,
            ..
        } => {
            if max_dim == 0 || short_side == 0 || tile_size == 0 {
                return Err("tile formula dimensions must be nonzero");
            }
        }
        ImageFormula::Patch {
            patch_size,
            max_patches,
            multiplier_den,
            ..
        } => {
            if patch_size == 0 || max_patches == 0 || multiplier_den == 0 {
                return Err("patch formula parameters must be nonzero");
            }
        }
        ImageFormula::Anthropic {
            max_long_edge,
            max_pixels,
            divisor,
        } => {
            if max_long_edge == 0 || max_pixels == 0 || divisor == 0 {
                return Err("anthropic formula parameters must be nonzero");
            }
        }
        ImageFormula::GeminiTile { tile_size, .. } => {
            if tile_size == 0 {
                return Err("gemini tile_size must be nonzero");
            }
        }
        ImageFormula::Fixed { .. } => {}
    }
    Ok(())
}

#[cfg(feature = "catalog")]
fn validate_audio_formula(formula: &AudioFormula) -> std::result::Result<(), &'static str> {
    match *formula {
        AudioFormula::LinearRate { tokens_den_ms, .. } => {
            if tokens_den_ms == 0 {
                return Err("linear_rate tokens_den_ms must be nonzero");
            }
        }
        AudioFormula::Chunked { chunk_ms, .. } => {
            if chunk_ms == 0 {
                return Err("chunked chunk_ms must be nonzero");
            }
        }
    }
    Ok(())
}

#[cfg(all(test, feature = "catalog"))]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn bundled_image_and_audio_catalogs_load_and_resolve() {
        let images = ImageCatalog::read(ImageCatalog::bundled_dir()).unwrap();
        assert_eq!(
            images
                .resolve(ModelId::new("gpt-4o").unwrap())
                .map(|id| id.as_str()),
            Some("openai-tile-85-170")
        );
        assert_eq!(
            images
                .resolve(ModelId::new("gpt-5.1").unwrap())
                .map(|id| id.as_str()),
            Some("openai-tile-70-140")
        );
        assert_eq!(
            images
                .resolve(ModelId::new("gpt-5.4").unwrap())
                .map(|id| id.as_str()),
            Some("openai-patch-32-x12")
        );
        assert_eq!(
            images
                .resolve(ModelId::new("claude-sonnet-5-5").unwrap())
                .map(|id| id.as_str()),
            Some("anthropic-image")
        );
        assert_eq!(
            images
                .resolve(ModelId::new("gemini-2.5-flash").unwrap())
                .map(|id| id.as_str()),
            Some("gemini-tile-258")
        );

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
    }
}
