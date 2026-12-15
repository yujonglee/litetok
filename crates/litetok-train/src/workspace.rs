//! Resolve repository inputs and install verified models into the registry.

use fs2::FileExt;
use litetok_registry::{Entry, Registry, Source, GENERATED, GENERATED_DIR, MANIFEST};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command as Process,
};
use tempfile::TempDir;

use crate::{
    cli::Command,
    dataset::{self, Corpus},
    error::{Error, Result},
    files,
    labels::{self, LabeledCorpus},
};

/// `LITETOK_*` environment variables read by the trainer and research tests.
#[derive(Default, Deserialize)]
pub struct Env {
    /// Directory or `s3://bucket/prefix` of a corpus to use instead of data/corpus.
    pub corpus: Option<String>,
    /// Expected corpus digest.
    pub corpus_sha256: Option<String>,
    /// Directory of prepared conversation replays (research only).
    #[allow(dead_code)]
    pub conversations: Option<PathBuf>,
    /// Print per-row errors when set to any value (research only).
    #[allow(dead_code)]
    pub report_row_errors: Option<String>,
}

impl Env {
    pub fn load() -> Result<Self> {
        Ok(envy::prefixed("LITETOK_").from_env()?)
    }
}

pub struct Workspace {
    root: PathBuf,
    registry: Registry,
    training: PathBuf,
}

impl Workspace {
    pub fn local() -> Result<Self> {
        let training = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let root = training.parent().unwrap().parent().unwrap().to_owned();
        Ok(Self {
            registry: Registry::read(Registry::bundled_dir())?,
            root,
            training,
        })
    }

    pub fn corpus(&self) -> Result<Corpus> {
        let env = Env::load()?;
        let source = dataset::source(
            env.corpus.map(Into::into),
            &self.training.join("data/corpus"),
        )?;
        dataset::load(source.as_ref(), env.corpus_sha256.as_deref())
    }

    pub fn tokenizers(&self, command: &Command) -> Result<Vec<&Entry>> {
        match command {
            Command::AllTokenizers => Ok(self.registry.entries().iter().collect()),
            Command::Family(family) => {
                let entries: Vec<_> = self.registry.by_family(*family).collect();
                if entries.is_empty() {
                    return Err(Error::EmptyFamily(*family));
                }
                Ok(entries)
            }
            Command::Tokenizers(names) => names
                .iter()
                .map(|name| {
                    self.registry
                        .get(name)
                        .ok_or_else(|| Error::Unregistered(name.clone()))
                })
                .collect(),
        }
    }

    pub fn label<'a>(&self, entry: &Entry, corpus: &'a Corpus) -> Result<LabeledCorpus<'a>> {
        labels::label_corpus(entry, &self.training.join("cache"), corpus)
    }

    pub fn stage(&self) -> Result<Stage<'_>> {
        // Keep the staged snapshot current until installation, even with two trainers running.
        let cache = self.training.join("cache");
        fs::create_dir_all(&cache)?;
        let lock = fs::File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(cache.join("training.lock"))?;
        lock.lock_exclusive()?;
        // A staged registry on the same filesystem, holding every trained tokenizer.
        let installed = Registry::bundled_dir();
        let scratch = tempfile::tempdir_in(installed.parent().unwrap())?;
        let model = scratch.path().join("tokenizers");
        fs::create_dir_all(&model)?;
        for entry in self.registry.entries() {
            let generated = entry.generated_dir();
            if generated.join(GENERATED[0]).exists() {
                let staged = stage_entry(&model, entry.id().as_str())?;
                for file in GENERATED {
                    fs::copy(generated.join(file), staged.join(file))?;
                }
            }
        }
        Ok(Stage {
            workspace: self,
            _lock: lock,
            _scratch: scratch,
            model,
        })
    }
}

/// Stages a tokenizer directory with a copy of its manifest; returns its `generated` directory.
fn stage_entry(stage: &Path, name: &str) -> std::io::Result<PathBuf> {
    let dir = stage.join(name);
    fs::create_dir_all(dir.join(GENERATED_DIR))?;
    fs::copy(
        Registry::bundled_dir().join(name).join(MANIFEST),
        dir.join(MANIFEST),
    )?;
    Ok(dir.join(GENERATED_DIR))
}

pub struct Stage<'a> {
    workspace: &'a Workspace,
    _lock: fs::File,
    // Removes the staged registry on drop.
    _scratch: TempDir,
    model: PathBuf,
}

impl Stage<'_> {
    pub fn write(
        &self,
        spec: &litetok_core::Spec<'_>,
        source: &Source,
        report: &serde_json::Value,
    ) {
        files::write_tokenizer(
            &stage_entry(&self.model, spec.id.as_str()).unwrap(),
            &self.workspace.root,
            source,
            spec,
            report,
        );
    }

    pub fn write_request(
        &self,
        spec: &litetok_core::SingleUserEstimator<'_>,
        source: &Source,
        report: &serde_json::Value,
    ) {
        files::write_request(
            &stage_entry(&self.model, spec.id.as_str()).unwrap(),
            &self.workspace.root,
            source,
            spec,
            report,
        );
    }

    fn verify(&self, names: &[String]) -> Result<()> {
        if names.is_empty() {
            return Ok(());
        }
        let status = Process::new(env!("CARGO"))
            .args(["test", "--quiet", "-p", "litetok-runtime"])
            .current_dir(&self.workspace.root)
            .env("LITETOK_REGISTRY_DIR", &self.model)
            .status()?;
        if !status.success() {
            return Err(Error::StagedTestFailed);
        }
        Ok(())
    }

    pub fn install(self) -> Result<()> {
        let mut names: Vec<_> = fs::read_dir(&self.model)
            .unwrap()
            .map(|e| e.unwrap())
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().into_string().unwrap())
            .collect();
        names.sort();
        self.verify(&names)?;

        // Each rename replaces one generated file. The hand-written files are left alone.
        let installed = Registry::bundled_dir();
        for name in &names {
            let generated = Path::new(name).join(GENERATED_DIR);
            fs::create_dir_all(installed.join(&generated)).map_err(Error::Install)?;
            for file in GENERATED {
                let path = generated.join(file);
                fs::rename(self.model.join(&path), installed.join(path)).map_err(Error::Install)?;
            }
        }
        eprintln!("installed: {}", names.join(", "));
        let missing: Vec<_> = self
            .workspace
            .registry
            .entries()
            .iter()
            .map(|entry| entry.id().as_str())
            .filter(|name| names.binary_search_by(|n| n.as_str().cmp(name)).is_err())
            .collect();
        if !missing.is_empty() {
            eprintln!(
                "registry entries without trained data: {}. The crate will not build until they are \
                trained or their directories removed.",
                missing.join(", ")
            );
        }
        Ok(())
    }
}
