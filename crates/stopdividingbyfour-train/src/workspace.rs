//! Resolve repository inputs and install verified models into the registry.

use fs2::FileExt;
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command as Process,
};
use stopdividingbyfour_registry::{Entry, GeneratedFile, Registry, GENERATED_DIR, MANIFEST};
use strum::VariantArray;
use tempfile::TempDir;

use crate::{
    cli::Selection,
    dataset::{self, Corpus},
    error::{Error, Result},
    files::{self, GoldenTexts},
    labels::{self, LabeledCorpus},
    training::{ArtifactBundle, TrainedArtifact},
};

/// `STOPDIVIDINGBYFOUR_*` environment variables read by the trainer and research tests.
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
        Ok(envy::prefixed("STOPDIVIDINGBYFOUR_").from_env()?)
    }
}

pub struct Workspace {
    root: PathBuf,
    registry_dir: PathBuf,
    registry: Registry,
    training: PathBuf,
}

pub fn load_corpus(training: &Path) -> Result<Corpus> {
    let env = Env::load()?;
    let source = dataset::source(env.corpus.map(Into::into), &training.join("data/corpus"))?;
    dataset::load(source.as_ref(), env.corpus_sha256.as_deref())
}

impl Workspace {
    pub fn local() -> Result<Self> {
        let training = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let root = training.parent().unwrap().parent().unwrap().to_owned();
        Self::with_registry_dir(root, training, Registry::bundled_dir().to_owned())
    }

    pub fn with_registry_dir(
        root: PathBuf,
        training: PathBuf,
        registry_dir: PathBuf,
    ) -> Result<Self> {
        Ok(Self {
            registry: Registry::read(&registry_dir)?,
            root,
            registry_dir,
            training,
        })
    }

    pub fn corpus(&self) -> Result<Corpus> {
        load_corpus(&self.training)
    }

    pub fn tokenizers(&self, command: &Selection) -> Result<Vec<&Entry>> {
        match command {
            Selection::AllTokenizers => Ok(self.registry.entries().iter().collect()),
            Selection::Family(family) => {
                let entries: Vec<_> = self.registry.by_family(*family).collect();
                if entries.is_empty() {
                    return Err(Error::EmptyFamily(*family));
                }
                Ok(entries)
            }
            Selection::Tokenizers(names) => names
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

    pub fn commit(&self, passed: &[ArtifactBundle<'_>]) -> Result<()> {
        if passed.is_empty() {
            return Ok(());
        }
        let mut stage = Stage::open(self)?;
        let golden = GoldenTexts::load(&self.root)?;
        for bundle in passed {
            stage.write_bundle(bundle, &golden)?;
        }
        stage.install()
    }
}

/// Stages a tokenizer directory with a copy of its manifest; returns its `generated` directory.
fn stage_entry(registry_dir: &Path, stage: &Path, name: &str) -> std::io::Result<PathBuf> {
    let dir = stage.join(name);
    fs::create_dir_all(dir.join(GENERATED_DIR))?;
    fs::copy(registry_dir.join(name).join(MANIFEST), dir.join(MANIFEST))?;
    Ok(dir.join(GENERATED_DIR))
}

/// Atomically swaps each modified tokenizer's `generated/` directory with rollback on error.
fn swap_generated_dirs(
    stage_root: &Path,
    installed_root: &Path,
    modified: &BTreeSet<String>,
) -> Result<()> {
    let mut swapped: Vec<PathBuf> = Vec::new();
    let mut backups: Vec<(PathBuf, PathBuf)> = Vec::new();

    for name in modified {
        let src = stage_root.join(name).join(GENERATED_DIR);
        let dst = installed_root.join(name).join(GENERATED_DIR);
        let backup = installed_root.join(name).join(".generated.old");
        if backup.exists() {
            let _ = fs::remove_dir_all(&backup);
        }
        let step = (|| -> std::io::Result<()> {
            if dst.exists() {
                fs::rename(&dst, &backup)?;
                backups.push((dst.clone(), backup.clone()));
            }
            fs::rename(&src, &dst)?;
            swapped.push(dst.clone());
            Ok(())
        })();
        if let Err(err) = step {
            for installed in swapped.into_iter().rev() {
                let _ = fs::remove_dir_all(&installed);
            }
            for (dst, backup) in backups.into_iter().rev() {
                let _ = fs::rename(&backup, &dst);
            }
            return Err(Error::Install(err));
        }
    }

    for (_, backup) in backups {
        let _ = fs::remove_dir_all(&backup);
    }
    Ok(())
}

struct Stage<'a> {
    workspace: &'a Workspace,
    _lock: fs::File,
    // Removes the staged registry on drop.
    _scratch: TempDir,
    model: PathBuf,
    seeded: BTreeSet<String>,
    modified: BTreeSet<String>,
}

impl<'a> Stage<'a> {
    fn open(workspace: &'a Workspace) -> Result<Self> {
        // Keep the staged snapshot current until installation, even with two trainers running.
        let cache = workspace.training.join("cache");
        fs::create_dir_all(&cache)?;
        let lock = fs::File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(cache.join("training.lock"))?;
        lock.lock_exclusive()?;
        // A staged registry on the same filesystem, holding every trained tokenizer.
        let scratch = tempfile::tempdir_in(
            workspace
                .registry_dir
                .parent()
                .unwrap_or(&workspace.registry_dir),
        )?;
        let model = scratch.path().join("tokenizers");
        fs::create_dir_all(&model)?;
        let mut seeded = BTreeSet::new();
        for entry in workspace.registry.entries() {
            if entry.model_path().exists() {
                let name = entry.id().as_str();
                let staged = stage_entry(&workspace.registry_dir, &model, name)?;
                let generated = entry.generated_dir();
                for file in GeneratedFile::VARIANTS.iter().map(|file| file.into_str()) {
                    fs::copy(generated.join(file), staged.join(file))?;
                }
                seeded.insert(name.to_owned());
            }
        }
        Ok(Self {
            workspace,
            _lock: lock,
            _scratch: scratch,
            model,
            seeded,
            modified: BTreeSet::new(),
        })
    }

    fn write_bundle(&mut self, bundle: &ArtifactBundle<'_>, golden: &GoldenTexts) -> Result<()> {
        let name = bundle.id.as_str();
        let dir = stage_entry(&self.workspace.registry_dir, &self.model, name)?;
        match &bundle.artifact {
            TrainedArtifact::Tokenizer { spec, report } => {
                files::write_tokenizer(&dir, golden, bundle.source, spec, report)?;
            }
            TrainedArtifact::Request { spec, report } => {
                files::write_request(&dir, golden, bundle.source, spec, report)?;
            }
        }
        self.modified.insert(name.to_owned());
        Ok(())
    }

    fn verify(&self) -> Result<()> {
        let status = Process::new(env!("CARGO"))
            .args(["test", "--quiet", "-p", "stopdividingbyfour-runtime"])
            .current_dir(&self.workspace.root)
            .env("STOPDIVIDINGBYFOUR_REGISTRY_DIR", &self.model)
            .status()?;
        if !status.success() {
            return Err(Error::StagedTestFailed);
        }
        Ok(())
    }

    fn install(self) -> Result<()> {
        if self.modified.is_empty() {
            return Ok(());
        }
        self.verify()?;
        self.install_verified()
    }

    fn install_verified(self) -> Result<()> {
        swap_generated_dirs(&self.model, &self.workspace.registry_dir, &self.modified)?;
        let installed_names: Vec<&str> = self.modified.iter().map(String::as_str).collect();
        eprintln!("installed: {}", installed_names.join(", "));
        let missing: Vec<_> = self
            .workspace
            .registry
            .entries()
            .iter()
            .map(|entry| entry.id().as_str())
            .filter(|name| !self.seeded.contains(*name) && !self.modified.contains(*name))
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

#[cfg(test)]
mod tests {
    use rstest::{fixture, rstest};
    use stopdividingbyfour_core::{Spec, FEATURE_COUNT};
    use stopdividingbyfour_registry::EstimatorId;

    use super::*;
    use crate::eval::{metrics, GateReport, MAX_TEST_MAPE};
    use crate::training::{FitReport, TokenizerReport};

    #[fixture]
    fn temp_workspace() -> (TempDir, Workspace) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let training = root.join("crates/stopdividingbyfour-train");
        let registry_dir = root.join("crates/stopdividingbyfour-registry/tokenizers");
        let golden_dir = root.join("crates/stopdividingbyfour-runtime/tests");
        fs::create_dir_all(&training).unwrap();
        fs::create_dir_all(&golden_dir).unwrap();
        fs::write(golden_dir.join("golden.toml"), "texts = [\"hello\"]\n").unwrap();

        let manifest =
            include_str!("../../stopdividingbyfour-registry/tokenizers/cl100k_base/tokenizer.toml");
        for name in ["alpha", "beta"] {
            let gen_dir = registry_dir.join(name).join(GENERATED_DIR);
            fs::create_dir_all(&gen_dir).unwrap();
            fs::write(registry_dir.join(name).join(MANIFEST), manifest).unwrap();
            for file in GeneratedFile::VARIANTS.iter().map(|file| file.into_str()) {
                fs::write(gen_dir.join(file), format!("original-{name}-{file}")).unwrap();
            }
        }
        let workspace = Workspace::with_registry_dir(root, training, registry_dir).unwrap();
        (tmp, workspace)
    }

    fn dummy_bundle<'a>(entry: &'a Entry) -> ArtifactBundle<'a> {
        let spec = Spec {
            id: EstimatorId::new(entry.id().as_str()).unwrap(),
            weights: stopdividingbyfour_core::LinearV1Weights::new([0.25; FEATURE_COUNT])
                .expect("finite coefficients"),
        };
        let empty = || metrics(std::iter::empty());
        let report = Box::new(TokenizerReport {
            tokenizer: entry.id().as_str(),
            family: entry.family,
            source: &entry.source,
            corpus: "deadbeef",
            count: "raw",
            rows: 0,
            fit: FitReport {
                objective: "MAPE by IRLS",
                lam: 0.01,
                steps: 60,
                weights: FEATURE_COUNT,
            },
            gate: GateReport {
                max_test_mape: MAX_TEST_MAPE,
                passed: true,
            },
            test: empty(),
            test_chars_per_4: empty(),
            validation: empty(),
            legacy_short: empty(),
            legacy_long: empty(),
        });
        ArtifactBundle {
            id: entry.id(),
            source: &entry.source,
            artifact: TrainedArtifact::Tokenizer { spec, report },
        }
    }

    #[rstest]
    fn commit_empty_is_noop(temp_workspace: (TempDir, Workspace)) {
        let (_tmp, workspace) = temp_workspace;
        workspace.commit(&[]).unwrap();
        assert!(!workspace.training.join("cache/training.lock").exists());
        assert_eq!(
            fs::read_to_string(workspace.registry_dir.join("alpha/generated/model.toml")).unwrap(),
            "original-alpha-model.toml"
        );
    }

    #[rstest]
    fn install_swaps_only_modified_entries(temp_workspace: (TempDir, Workspace)) {
        let (_tmp, workspace) = temp_workspace;
        let alpha = workspace.registry.get("alpha").unwrap();
        let bundle = dummy_bundle(alpha);
        let golden = GoldenTexts::load(&workspace.root).unwrap();

        let mut stage = Stage::open(&workspace).unwrap();
        stage.write_bundle(&bundle, &golden).unwrap();
        stage.install_verified().unwrap();

        let alpha_model =
            fs::read_to_string(workspace.registry_dir.join("alpha/generated/model.toml")).unwrap();
        assert!(alpha_model.contains("[weights]"));
        let beta_model =
            fs::read_to_string(workspace.registry_dir.join("beta/generated/model.toml")).unwrap();
        assert_eq!(beta_model, "original-beta-model.toml");
        assert!(!workspace.registry_dir.join("alpha/.generated.old").exists());
    }

    #[rstest]
    fn swap_rolls_back_on_mid_batch_error(temp_workspace: (TempDir, Workspace)) {
        let (_tmp, workspace) = temp_workspace;
        let stage_root = workspace.root.join("fake-stage");
        let alpha_stage = stage_root.join("alpha/generated");
        fs::create_dir_all(&alpha_stage).unwrap();
        fs::write(alpha_stage.join("model.toml"), "new-alpha").unwrap();
        // Deliberately omit `beta/generated` from `stage_root` so the second rename fails.

        let modified = BTreeSet::from(["alpha".to_owned(), "beta".to_owned()]);
        let err = swap_generated_dirs(&stage_root, &workspace.registry_dir, &modified).unwrap_err();
        assert!(matches!(err, Error::Install(_)));

        // Both alpha and beta must retain their original generated directories.
        assert_eq!(
            fs::read_to_string(workspace.registry_dir.join("alpha/generated/model.toml")).unwrap(),
            "original-alpha-model.toml"
        );
        assert_eq!(
            fs::read_to_string(workspace.registry_dir.join("beta/generated/model.toml")).unwrap(),
            "original-beta-model.toml"
        );
        assert!(!workspace.registry_dir.join("alpha/.generated.old").exists());
        assert!(!workspace.registry_dir.join("beta/.generated.old").exists());
    }
}
