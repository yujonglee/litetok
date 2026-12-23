//! TOML catalogs for the three media modalities.
use std::{
    collections::BTreeMap,
    fmt::Debug,
    fs,
    path::{Path, PathBuf},
};

use serde::{de::DeserializeOwned, Deserialize};

use super::{AudioFormula, ImageFormula, VideoFormula};
use crate::{
    sources::read_toml, Audio, AudioSpecId, Error, Image, ImageSpecId, ModalityTarget, ModelId,
    ModelResolver, Result, Video, VideoSpecId,
};

pub trait MediaKind: ModalityTarget + Default {
    type Formula: Copy + Debug + Eq + DeserializeOwned;
    const DIR: &'static str;
    /// Borrow a spec name already checked by `is_safe_stem` during insertion.
    fn id(name: &str) -> Self::Id<'_>;
}

impl MediaKind for Image {
    type Formula = ImageFormula;
    const DIR: &'static str = concat!(env!("CARGO_MANIFEST_DIR"), "/media/image");

    fn id(name: &str) -> ImageSpecId<'_> {
        ImageSpecId(name)
    }
}

/// All image specifications and model-to-spec rules read from `media/image/*.toml`.
pub type ImageCatalog = MediaCatalog<Image>;
/// One registered image specification read from `media/image/<id>.toml`.
pub type ImageCatalogEntry = MediaCatalogEntry<Image>;

impl MediaKind for Audio {
    type Formula = AudioFormula;
    const DIR: &'static str = concat!(env!("CARGO_MANIFEST_DIR"), "/media/audio");

    fn id(name: &str) -> AudioSpecId<'_> {
        AudioSpecId(name)
    }
}

/// All audio specifications and model-to-spec rules read from `media/audio/*.toml`.
pub type AudioCatalog = MediaCatalog<Audio>;
/// One registered audio specification read from `media/audio/<id>.toml`.
pub type AudioCatalogEntry = MediaCatalogEntry<Audio>;

impl MediaKind for Video {
    type Formula = VideoFormula;
    const DIR: &'static str = concat!(env!("CARGO_MANIFEST_DIR"), "/media/video");

    fn id(name: &str) -> VideoSpecId<'_> {
        VideoSpecId(name)
    }
}

/// All video specifications and model-to-spec rules read from `media/video/*.toml`.
pub type VideoCatalog = MediaCatalog<Video>;
/// One registered video specification read from `media/video/<id>.toml`.
pub type VideoCatalogEntry = MediaCatalogEntry<Video>;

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

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaCatalogEntry<M: MediaKind> {
    name: String,
    pub formula: M::Formula,
}

impl<M: MediaKind> MediaCatalogEntry<M> {
    pub fn id(&self) -> M::Id<'_> {
        M::id(&self.name)
    }
}

#[derive(Debug, Default)]
pub struct MediaCatalog<M: MediaKind> {
    entries: BTreeMap<String, MediaCatalogEntry<M>>,
    models: BTreeMap<String, String>,
    prefixes: BTreeMap<String, String>,
}

impl<M: MediaKind> MediaCatalog<M> {
    /// The spec directory for this modality shipped with the registry.
    pub fn bundled_dir() -> &'static Path {
        Path::new(M::DIR)
    }

    pub fn read(dir: &Path) -> Result<Self> {
        let mut catalog = Self::default();
        for path in toml_files(dir)? {
            catalog.insert(&path)?;
        }
        Ok(catalog)
    }

    fn insert(&mut self, path: &Path) -> Result<()> {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|name| crate::id::is_safe_stem(name))
            .ok_or_else(|| Error::InvalidId {
                path: path.to_owned(),
            })?;
        let manifest = read_toml::<MediaManifest<_>>(path)?;
        insert_rules(
            path,
            &mut self.models,
            manifest.models,
            name,
            "invalid model ID",
            "duplicate model ID in media catalog",
        )?;
        insert_rules(
            path,
            &mut self.prefixes,
            manifest.prefixes,
            name,
            "invalid model prefix",
            "duplicate model prefix in media catalog",
        )?;
        let entry = MediaCatalogEntry {
            name: name.to_owned(),
            formula: manifest.formula,
        };
        if self.entries.insert(entry.name.clone(), entry).is_some() {
            return Err(Error::Manifest {
                path: path.to_owned(),
                reason: "duplicate media spec ID",
            });
        }
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&MediaCatalogEntry<M>> {
        self.entries.get(id)
    }

    pub fn entries(&self) -> impl Iterator<Item = &MediaCatalogEntry<M>> {
        self.entries.values()
    }

    pub fn models(&self) -> impl Iterator<Item = (&str, M::Id<'_>)> {
        self.models
            .iter()
            .map(|(model, spec)| (model.as_str(), M::id(spec)))
    }

    pub fn prefixes(&self) -> impl Iterator<Item = (&str, M::Id<'_>)> {
        self.prefixes
            .iter()
            .map(|(prefix, spec)| (prefix.as_str(), M::id(spec)))
    }
}

impl<M: MediaKind> ModelResolver<M> for MediaCatalog<M> {
    fn exact(&self, model: &str) -> Option<M::Id<'_>> {
        self.models.get(model).map(|spec| M::id(spec))
    }

    fn prefixes(&self) -> impl Iterator<Item = (&str, M::Id<'_>)> {
        self.prefixes()
    }
}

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
