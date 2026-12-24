//! Builds the registry's generated files from the repository's inputs, and writes them.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

use rayon::prelude::*;
use serde::Deserialize;
use stopdividingbyfour_core::{LinearV1Weights, FEATURE_NAMES};
use stopdividingbyfour_registry::{
    snapshot::{self, Snapshot},
    sources::{self as registry_sources, SourceLock, LOCK},
    AudioCatalog, CatalogEntry, GeneratedFile, ImageCatalog, LabelSource, ModelCatalog, Registry,
    COUNTS, GENERATED_DIR, MANIFEST,
};

use crate::{
    cli::Pin,
    dataset::{self, Corpus},
    error::{all, Error, Result},
    files::{self, Generated, GoldenTexts},
    fit,
    labels::{self, Labels},
    requests,
    sharing::Sharing,
    sources::{self, Hub},
    training::{self, Design, Fit},
};

pub const FAMILIES: &str = "crates/stopdividingbyfour-registry/families";
pub const TOKENIZERS: &str = "crates/stopdividingbyfour-registry/tokenizers";
/// Downloaded tokenizer files by SHA-256. Git ignores them.
pub const CACHE: &str = "crates/stopdividingbyfour-train/cache";

/// `STOPDIVIDINGBYFOUR_*` environment variables read by the trainer.
#[derive(Default, Deserialize)]
pub struct Env {
    /// Directory or `s3://bucket/prefix` of a corpus to use instead of data/corpus.
    pub corpus: Option<String>,
    /// Expected corpus digest.
    pub corpus_sha256: Option<String>,
}

impl Env {
    pub fn load() -> Result<Self> {
        Ok(envy::prefixed("STOPDIVIDINGBYFOUR_").from_env()?)
    }

    /// Whether to train on another corpus than the committed one.
    pub fn alternate(&self) -> bool {
        self.corpus.is_some()
    }

    /// The corpus that the environment selects, or the committed one.
    pub fn load_corpus(&self) -> Result<Corpus> {
        let default = root().join("crates/stopdividingbyfour-train/data/corpus");
        let source = dataset::source(self.corpus.as_ref().map(Into::into), &default)?;
        dataset::load(source.as_ref(), self.corpus_sha256.as_deref())
    }
}

/// The repository this trainer was compiled in.
pub fn root() -> &'static Path {
    let ancestor = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2);
    ancestor.expect("this crate is two directories below the root")
}

/// Contents by path relative to the repository root.
pub type Files = BTreeMap<PathBuf, Vec<u8>>;

/// A fit of provider-reported request counts. Its manifest is hand-written.
pub struct RequestInput {
    pub id: String,
    /// tokenizer.toml
    pub manifest: String,
    /// counts.json
    pub counts: Vec<u8>,
}

/// Everything the generated files depend on.
pub struct Inputs {
    pub corpus: Corpus,
    pub golden: GoldenTexts,
    /// Label files by tokenizer. They can be stale until `labels::refresh`.
    pub labels: BTreeMap<String, Labels>,
    /// Family files and source rules by path relative to the family directory.
    pub families: BTreeMap<PathBuf, String>,
    pub lock: SourceLock,
    pub requests: Vec<RequestInput>,
    images: ImageCatalog,
    audio: AudioCatalog,
    /// The installed files of fits whose provider counts belong to another corpus, by tokenizer.
    kept: BTreeMap<String, Files>,
}

fn tokenizer_dir(id: &str) -> PathBuf {
    Path::new(TOKENIZERS).join(id)
}

/// The directories below `TOKENIZERS`, relative to the root.
fn tokenizer_dirs(root: &Path) -> Result<Vec<PathBuf>> {
    let mut dirs = Vec::new();
    for item in fs::read_dir(root.join(TOKENIZERS))? {
        let item = item?;
        if item.file_type()?.is_dir() {
            dirs.push(Path::new(TOKENIZERS).join(item.file_name()));
        }
    }
    dirs.sort();
    Ok(dirs)
}

impl Inputs {
    pub fn read(root: &Path, corpus: Corpus) -> Result<Self> {
        let families = root.join(FAMILIES);
        let mut requests = Vec::new();
        for dir in tokenizer_dirs(root)? {
            if let Some(counts) = read(&root.join(&dir).join(COUNTS))? {
                let id = dir.file_name().expect("a named directory");
                requests.push(RequestInput {
                    id: id.to_string_lossy().into_owned(),
                    manifest: fs::read_to_string(root.join(dir).join(MANIFEST))?,
                    counts,
                });
            }
        }
        Ok(Self {
            corpus,
            golden: GoldenTexts::load(root)?,
            labels: labels::read(&root.join(labels::DIRECTORY))?,
            families: registry_sources::declarations(&families)?,
            lock: SourceLock::read(&families)?,
            requests,
            images: ImageCatalog::read(ImageCatalog::bundled_dir())?,
            audio: AudioCatalog::read(AudioCatalog::bundled_dir())?,
            kept: BTreeMap::new(),
        })
    }

    /// Keeps the installed fits whose provider counts do not cover this corpus. Only the committed
    /// corpus can be sent to a provider.
    fn keep_provider_fits(&mut self, root: &Path) -> Result<()> {
        let mut ids = Vec::new();
        for labels in self.labels.values().filter(|labels| labels.hosted()) {
            if matches!(labels.check(&self.corpus), Err(Error::UncollectedLabels(_))) {
                ids.push(labels.id.clone());
            }
        }
        for request in &self.requests {
            if matches!(
                request.generate(&self.corpus, &self.golden),
                Err(Error::RequestCoverage { .. })
            ) {
                ids.push(request.id.clone());
            }
        }
        for id in ids {
            eprintln!("keeping {id}: its provider counts belong to another corpus");
            let mut files = Files::new();
            let dir = tokenizer_dir(&id);
            if root.join(&dir).is_dir() {
                installed(root, &dir, &mut files)?;
            }
            self.kept.insert(id, files);
        }
        Ok(())
    }

    fn parse(&self, lock: SourceLock) -> Result<ModelCatalog> {
        Ok(ModelCatalog::parse(
            Path::new(FAMILIES),
            &self.families,
            lock,
        )?)
    }

    /// The declared tokenizers, without checking their fits.
    pub fn catalog(&self) -> Result<ModelCatalog> {
        self.parse(self.lock.clone())
    }

    /// The tokenizers whose labels must count this corpus, with the source to count.
    pub fn declared<'a>(
        &'a self,
        catalog: &'a ModelCatalog,
    ) -> impl Iterator<Item = (&'a CatalogEntry, &'a LabelSource)> {
        catalog
            .entries()
            .filter(|entry| !self.kept.contains_key(entry.id().as_str()))
            .filter_map(|entry| Some((entry, entry.label_source.as_ref()?)))
    }

    /// The labels of every declared tokenizer. Fails if a label file is missing, stale or not
    /// declared.
    fn current_labels(&self, catalog: &ModelCatalog) -> Result<BTreeMap<&str, &Labels>> {
        let declared = self.declared(catalog).map(|(entry, source)| {
            labels::current(&self.labels, entry.id().as_str(), source, &self.corpus)
        });
        let undeclared = self.labels.keys().filter(|id| {
            let entry = catalog.get(id);
            entry.is_none_or(|entry| entry.label_source.is_none())
        });
        let undeclared = undeclared.map(|id| Err(Error::UndeclaredLabels(id.clone())));
        let labels = all(declared.chain(undeclared))?;
        Ok(labels.into_iter().map(|l| (l.id.as_str(), l)).collect())
    }

    /// Decides which fit each tokenizer uses. Returns a description of each new decision, and
    /// notes about fits that could be shared.
    fn assign(&mut self) -> Result<(BTreeMap<String, String>, Vec<String>)> {
        let catalog = self.catalog()?;
        let mut labels = self.current_labels(&catalog)?;
        labels.retain(|id, _| catalog.get(id).is_some_and(|entry| entry.exclude.is_none()));
        let design = Design::new(self.corpus.split("train"), &fit::RAW);
        let sharing = Sharing {
            rows: self.corpus.split("train"),
            labels: &self.labels,
            out_of_fold: &training::out_of_fold_by_id(&design, labels.into_values()),
        };
        let mut fits = self.lock.fits.clone();
        let decided = sharing.assign(&mut fits);
        let notes = sharing.suggestions(&fits);
        self.lock.fits = fits;
        Ok((decided, notes))
    }

    /// The files that `train` can change besides the generated ones.
    fn declarations(&self) -> Result<Files> {
        let families = self.families.iter().map(|(path, text)| {
            let path = Path::new(FAMILIES).join(path);
            Ok((path, text.clone().into_bytes()))
        });
        let labels = self.labels.values();
        let labels = labels.map(|labels| Ok((labels::file(&labels.id), labels.render()?)));
        families.chain(labels).collect()
    }
}

impl RequestInput {
    fn generate(&self, corpus: &Corpus, golden: &GoldenTexts) -> Result<Generated> {
        let registry = Registry::from_manifests(&[(&self.id, &self.manifest)])?;
        requests::generate(&registry.entries()[0], &self.counts, corpus, golden)
    }

    fn files(&self, corpus: &Corpus, golden: &GoldenTexts) -> Result<Files> {
        let counts = (tokenizer_dir(&self.id).join(COUNTS), self.counts.clone());
        let generated = self.generate(corpus, golden)?;
        let mut files = fit_files(&self.id, self.manifest.clone(), generated);
        files.extend([counts]);
        Ok(files)
    }
}

/// A fit's directory.
fn fit_files(id: &str, manifest: String, generated: Generated) -> Files {
    let dir = tokenizer_dir(id);
    let generated = generated.map(|(file, text)| {
        let path = dir.join(GENERATED_DIR).join(file.into_str());
        (path, text.into_bytes())
    });
    let manifest = (dir.join(MANIFEST), manifest.into_bytes());
    generated.into_iter().chain([manifest]).collect()
}

/// The source lock and every file below `TOKENIZERS`. Depends only on the inputs: it uses no
/// network and writes nothing. Reports every fit that cannot be made or misses its gate.
pub fn build(inputs: &Inputs) -> Result<Files> {
    let declared = inputs.catalog()?;
    let labels = inputs.current_labels(&declared)?;
    let mut lock = inputs.lock.clone();
    let references: Vec<_> = labels.values().copied().collect();
    lock.probes = sources::probes(&inputs.corpus, &references);
    lock.raw_counts = sources::raw_counts(inputs, &declared)?;
    let catalog = inputs.parse(lock.clone())?;
    catalog.validate()?;

    let requests = inputs
        .requests
        .par_iter()
        .filter(|request| !inputs.kept.contains_key(&request.id))
        .map(|request| request.files(&inputs.corpus, &inputs.golden));
    let requests = all(requests.collect::<Vec<_>>());
    let fits = all([raw_fits(inputs, &catalog, &labels), requests])?;
    let mut files: Files = fits.into_iter().flatten().flatten().collect();
    for kept in inputs.kept.values() {
        files.extend(kept.clone());
    }
    check_registry(inputs, &catalog, &files)?;
    let path = Path::new(FAMILIES).join(LOCK);
    files.insert(path, toml::to_string(&lock)?.into_bytes());
    Ok(files)
}

/// The files of each raw-text fit. `labels` are current.
fn raw_fits(
    inputs: &Inputs,
    catalog: &ModelCatalog,
    labels: &BTreeMap<&str, &Labels>,
) -> Result<Vec<Files>> {
    let labels_of = |id: &str| {
        let labels = labels.get(id).copied();
        labels.ok_or_else(|| Error::UncollectedLabels(id.to_owned()))
    };
    // Tokenizers with equal counts publish one fit, under its owner's ID.
    let published = inputs.lock.fits.iter().filter(|(id, _)| {
        let policy = catalog.get(id).and_then(|entry| entry.estimator.as_ref());
        policy.is_some_and(|policy| policy.id == **id) && !inputs.kept.contains_key(*id)
    });
    let published = published.map(|(id, donor)| Ok((labels_of(id)?, labels_of(donor)?)));
    let published = all(published)?;

    let design = Design::new(inputs.corpus.split("train"), &fit::RAW);
    let unequal = published.iter().filter(|(own, donor)| own.id != donor.id);
    let compared: BTreeMap<_, _> = unequal
        .flat_map(|&(own, donor)| [own, donor])
        .map(|labels| (&labels.id, labels))
        .collect();
    let sharing = Sharing {
        rows: inputs.corpus.split("train"),
        labels: &inputs.labels,
        out_of_fold: &training::out_of_fold_by_id(&design, compared.into_values()),
    };
    let donors: BTreeMap<_, _> = published
        .iter()
        .map(|&(_, donor)| (&donor.id, donor))
        .collect();
    let weights: BTreeMap<_, _> = donors
        .into_par_iter()
        .map(|(id, donor)| {
            let weights = training::train(&design, &fit::RAW, donor.split("train"));
            (id, weights)
        })
        .collect();
    let generate = |&(own, donor): &(&Labels, &Labels)| {
        let id = &own.id;
        let source = donor.pin()?;
        if *id != donor.id && !sharing.allows(id, &donor.id) {
            return Err(Error::Share {
                id: id.clone(),
                donor: donor.id.clone(),
            });
        }
        let family = catalog.get(id).expect("validated fit").family();
        let fit = Fit {
            id,
            family,
            source: &source,
            weights: weights[&donor.id],
        };
        let generated = training::generate(fit, own, &inputs.corpus, &inputs.golden)?;
        Ok(fit_files(id, files::manifest(family, &source)?, generated))
    };
    all(published.par_iter().map(generate).collect::<Vec<_>>())
}

/// Applies the checks that the runtime's build and the published snapshot make.
fn check_registry(inputs: &Inputs, catalog: &ModelCatalog, files: &Files) -> Result<()> {
    let text = |path: &Path| String::from_utf8_lossy(&files[path]);
    let manifests: Vec<_> = files
        .keys()
        .filter(|path| path.ends_with(MANIFEST))
        .filter_map(|path| Some((path.parent()?.file_name()?.to_string_lossy(), text(path))))
        .collect();
    let manifests: Vec<_> = manifests
        .iter()
        .map(|(id, text)| (&**id, &**text))
        .collect();
    let registry = Registry::from_manifests(&manifests)?;
    catalog.validate_estimators(&registry)?;
    let fits = registry.entries().iter().map(|entry| {
        let id = entry.id().as_str();
        let model = Path::new(GENERATED_DIR).join(GeneratedFile::Model.into_str());
        let weights = entry.parse_weights(
            &text(&tokenizer_dir(id).join(model)),
            LinearV1Weights::CONTRACT,
            &FEATURE_NAMES,
        );
        let weights = weights.map_err(|reason| Error::Weights {
            id: id.to_owned(),
            reason,
        })?;
        let bits = weights.map(f32::to_bits);
        let contract = LinearV1Weights::CONTRACT;
        Ok(snapshot::Fit::from_entry(catalog, entry, contract, bits))
    });
    Snapshot::bundled(catalog, all(fits)?, &inputs.images, &inputs.audio)
        .map_err(Error::Snapshot)?;
    Ok(())
}

fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Adds every file below `dir`, which is relative to `root`.
fn installed(root: &Path, dir: &Path, files: &mut Files) -> Result<()> {
    for item in fs::read_dir(root.join(dir))? {
        let item = item?;
        let path = dir.join(item.file_name());
        if item.file_type()?.is_dir() {
            installed(root, &path, files)?;
        } else {
            files.insert(path, fs::read(item.path())?);
        }
    }
    Ok(())
}

/// Paths that are missing or differ from `files`, and those that `files` does not explain below
/// `TOKENIZERS`. A directory without any expected file is listed as a whole.
pub fn stale(root: &Path, files: &Files) -> Result<Vec<PathBuf>> {
    let mut stale = BTreeSet::new();
    for (path, contents) in files {
        if read(&root.join(path))?.as_ref() != Some(contents) {
            stale.insert(path.clone());
        }
    }
    for dir in tokenizer_dirs(root)? {
        if !files.keys().any(|path| path.starts_with(&dir)) {
            stale.insert(dir);
            continue;
        }
        let mut found = Files::new();
        installed(root, &dir, &mut found)?;
        stale.extend(found.into_keys().filter(|path| !files.contains_key(path)));
    }
    Ok(stale.into_iter().collect())
}

/// Writes the changed files, then removes the unexpected ones.
pub fn write(root: &Path, files: &Files) -> Result<()> {
    let mut unexpected = Vec::new();
    for path in stale(root, files)? {
        let target = root.join(&path);
        if let Some(contents) = files.get(&path) {
            fs::create_dir_all(target.parent().expect("a file has a directory"))?;
            fs::write(target, contents)?;
        } else {
            unexpected.push(target);
        }
    }
    for path in unexpected {
        if path.is_dir() {
            fs::remove_dir_all(path)?;
        } else {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// The split that a report's gate limits, and its error in percent.
fn gated_mape(report: &[u8]) -> Option<(&'static str, f64)> {
    let report: serde_json::Value = serde_json::from_slice(report).ok()?;
    ["validation", "test"].into_iter().find_map(|split| {
        let mape = report.get(split)?["all"]["mape"].as_f64()?;
        Some((split, 100.0 * mape))
    })
}

/// Describes what `write` changes: a line for each new decision and each changed report, the
/// removed paths, and the number of changed files.
fn changes(
    root: &Path,
    files: &Files,
    mut decided: BTreeMap<String, String>,
) -> Result<Vec<String>> {
    let stale = stale(root, files)?;
    let mut errors = BTreeMap::new();
    for path in stale
        .iter()
        .filter(|path| path.ends_with(GeneratedFile::Report.into_str()))
    {
        let Some(new) = files.get(path).and_then(|report| gated_mape(report)) else {
            continue;
        };
        let id = path.ancestors().nth(2).and_then(Path::file_name);
        let id = id.expect("a report is in its fit's directory");
        let (split, mape) = new;
        let old = read(&root.join(path))?.and_then(|report| gated_mape(&report));
        let old = old.map_or(String::new(), |(_, old)| format!("{old:.2}% -> "));
        let id = id.to_string_lossy().into_owned();
        let refit = stale.contains(&path.with_file_name(GeneratedFile::Model.into_str()));
        let change = if refit { "refit" } else { "report only" };
        decided.entry(id.clone()).or_insert_with(|| change.into());
        errors.insert(id, format!("  {split} {old}{mape:.2}%"));
    }
    let mut lines: Vec<_> = decided
        .into_iter()
        .map(|(id, decision)| {
            let error = errors.remove(&id).unwrap_or_default();
            format!("{id}  {decision}{error}")
        })
        .collect();
    let removed = stale.iter().filter(|path| !files.contains_key(*path));
    lines.extend(removed.map(|path| format!("removed {}", path.display())));
    lines.push(match stale.len() {
        0 => "no fit or label changed".into(),
        1 => "1 path changed".into(),
        n => format!("{n} paths changed"),
    });
    Ok(lines)
}

/// Adds to a missed gate how to keep a tokenizer that is not in the repository yet.
fn suggest_exclusion(root: &Path, inputs: &Inputs, error: Error) -> Error {
    let Error::Gate { id, mape, .. } = &error else {
        return match error {
            Error::Several(errors) => {
                let errors = errors.into_iter();
                Error::Several(
                    errors
                        .map(|error| suggest_exclusion(root, inputs, error))
                        .collect(),
                )
            }
            error => error,
        };
    };
    let name = format!("{id}.toml");
    let path = inputs.families.keys().find(|path| path.ends_with(&name));
    let path = path.map(|path| Path::new(FAMILIES).join(path));
    let Some(path) = path.filter(|path| !root.join(path).exists()) else {
        return error;
    };
    let reason = format!("Validation error is {mape:.2}%.");
    let source = inputs.labels.get(id).map(|labels| &labels.source);
    match source.and_then(|source| sources::family_file(source, Some(&reason))) {
        Some(file) => Error::NewGate {
            gate: Box::new(error),
            path,
            file,
        },
        None => error,
    }
}

/// Pins repositories, counts what has no current labels, decides which fits are shared, and
/// rebuilds every generated file. Writes nothing unless all of it succeeds. With an `alternate`
/// corpus, fits of provider counts stay as they are.
pub fn train(root: &Path, corpus: Corpus, alternate: bool, pins: &[Pin], hub: Hub) -> Result<()> {
    let mut inputs = Inputs::read(root, corpus)?;
    sources::check_pins(&inputs.catalog()?, pins)?;
    if alternate {
        inputs.keep_provider_fits(root)?;
    }
    let cache = root.join(CACHE);
    // Pins are compared with the labels of the other tokenizers.
    labels::refresh(&mut inputs, &cache)?;
    let mut lines = sources::pin(&mut inputs, pins, hub)?;
    let (decided, notes) = inputs.assign()?;
    sources::verify(&mut inputs, &cache)?;
    let mut files = build(&inputs).map_err(|error| suggest_exclusion(root, &inputs, error))?;
    files.extend(inputs.declarations()?);
    lines.extend(changes(root, &files, decided)?);
    lines.extend(notes);
    write(root, &files)?;
    for line in lines {
        println!("{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use stopdividingbyfour_core::{LinearV1Weights, Spec, FEATURE_NAMES};
    use stopdividingbyfour_registry::{EstimatorId, ModelId, Registry};

    use super::*;
    use crate::{
        fit::{MinCost, RAW},
        testing::*,
    };

    fn build_all(root: &Path) -> Result<Files> {
        build(&inputs(root))
    }

    #[rstest]
    fn committed_files_match_the_labels() {
        let stale = stale(root(), &build_all(root()).unwrap()).unwrap();
        assert!(
            stale.is_empty(),
            "run `mise exec -- pnpm nx run stopdividingbyfour-train:train`: {stale:?}"
        );
    }

    /// The weights are stored as `f32`, after the solver that enforces the minimum.
    #[rstest]
    fn shipped_weights_count_repeated_camel_case() {
        let MinCost { text, tokens } = RAW.min_cost;
        let registry = Registry::read(Registry::bundled_dir()).unwrap();
        for entry in registry.entries() {
            let weights = entry
                .read_weights(LinearV1Weights::CONTRACT, &FEATURE_NAMES)
                .unwrap();
            let spec = Spec {
                id: EstimatorId::new(entry.id().as_str()).unwrap(),
                weights: LinearV1Weights::new(weights).unwrap(),
            };
            let added = spec.raw(text.repeat(100).as_bytes()) - spec.raw(text.as_bytes());
            assert!(
                added / 99.0 > tokens - 1e-3,
                "{}: {}",
                entry.id(),
                added / 99.0
            );
        }
    }

    #[rstest]
    fn every_label_file_resolves() {
        let inputs = inputs(root());
        let catalog = inputs.catalog().unwrap();
        assert!(!inputs.labels.is_empty());
        for id in inputs.labels.keys() {
            let excluded = catalog.get(id).unwrap().exclude.is_some();
            let fitted = inputs.lock.fits.contains_key(id);
            assert!(
                excluded != fitted,
                "{id} needs a [fits] row or an exclude reason, not both"
            );
        }
    }

    #[rstest]
    fn write_repairs_exactly_the_stale_files() {
        let copy = copy(&["llama3", REQUEST]);
        let root = copy.path();
        let before = contents(root);
        let files = build_all(root).unwrap();
        assert_eq!(contents(root), before, "building writes nothing");
        write(root, &files).unwrap();
        assert!(stale(root, &files).unwrap().is_empty());
        let written = contents(root);
        // Three files for each fit, and the manifest of the raw-text one.
        assert_eq!(written.len(), before.len() + 7);

        let edited = generated("llama3", "model.toml");
        let extra = generated("llama3", "old.toml");
        let missing = generated(REQUEST, "golden.toml");
        let unknown = Path::new(TOKENIZERS).join("removed");
        fs::write(root.join(&edited), "edited").unwrap();
        fs::write(root.join(&extra), "extra").unwrap();
        fs::remove_file(root.join(&missing)).unwrap();
        fs::create_dir_all(root.join(&unknown).join("generated")).unwrap();
        fs::write(root.join(&unknown).join("generated/model.toml"), "old").unwrap();
        let expected = [missing, edited, extra, unknown.clone()];
        assert_eq!(stale(root, &files).unwrap(), expected);
        write(root, &files).unwrap();
        assert_eq!(contents(root), written);
        assert!(!root.join(unknown).exists());
    }

    /// Rewrites one split of a label file as if every text were one token.
    fn break_split(root: &Path, id: &str, split: &str) {
        let path = root.join(labels::file(id));
        let mut labels = Labels::read(&path).unwrap();
        labels.counts.get_mut(split).unwrap().fill(1);
        fs::write(path, labels.render().unwrap()).unwrap();
    }

    #[rstest]
    fn every_missed_gate_is_reported() {
        let copy = copy(&["o200k_base", "muse-spark", "cl100k_base"]);
        for id in ["o200k_base", "cl100k_base"] {
            break_split(copy.path(), id, "validation");
        }
        // The other pinned files no longer have the counts of these labels.
        let mut lock = read_lock(copy.path());
        lock.artifact.retain(|a| a.tokenizer == "muse-spark");
        write_lock(copy.path(), &lock);
        let error = build_all(copy.path()).unwrap_err().to_string();
        for id in ["o200k_base", "cl100k_base"] {
            assert!(error.contains(&format!("{id}: validation MAPE")), "{error}");
        }
        assert_eq!(error.matches("above the limit of 20%").count(), 2);
        assert!(!error.contains("muse-spark"), "{error}");
    }

    #[rstest]
    fn test_errors_change_only_the_report_and_the_evidence() {
        let copy = copy(&["p50k_base", "r50k_base"]);
        let root = copy.path();
        write(root, &build_all(root).unwrap()).unwrap();
        break_split(root, "p50k_base", "test");
        let lock = Path::new(FAMILIES).join(LOCK);
        assert_eq!(
            stale(root, &build_all(root).unwrap()).unwrap(),
            [lock, generated("p50k_base", "report.json")]
        );
    }

    #[rstest]
    fn labels_must_be_declared_and_complete() {
        let copy = copy(&["llama3", "grok-4.7", "p50k_base"]);
        let root = copy.path();
        fs::remove_file(root.join(labels::file("llama3"))).unwrap();
        fs::remove_file(root.join(labels::file("grok-4.7"))).unwrap();
        fs::remove_file(root.join(FAMILIES).join("bpe/p50k_base.toml")).unwrap();
        let error = build_all(root).unwrap_err().to_string();
        let lines: Vec<_> = error.lines().collect();
        assert_eq!(lines.len(), 3, "{error}");
        assert!(lines[0].contains("collect_hosted.py grok-4.7"), "{error}");
        assert!(lines[1].starts_with("llama3: the raw-text labels are missing"));
        assert!(lines[2].starts_with("p50k_base: no family file declares"));
    }

    #[rstest]
    fn hosted_labels_are_required_before_anything_is_counted() {
        let copy = copy(&["llama3", "grok-4.7"]);
        let root = copy.path();
        for id in ["llama3", "grok-4.7"] {
            fs::remove_file(root.join(labels::file(id))).unwrap();
        }
        let before = contents(root);
        let error = train_with(root, &[], b"").unwrap_err();
        assert!(matches!(&error, Error::Several(errors)
            if matches!(errors[..], [Error::UncollectedLabels(_)])));
        assert_eq!(contents(root), before);
    }

    #[rstest]
    fn missing_local_labels_are_counted_again() {
        let copy = copy(&["p50k_base"]);
        let root = copy.path();
        let path = root.join(labels::file("p50k_base"));
        let labels = fs::read(&path).unwrap();
        fs::remove_file(&path).unwrap();
        train_with(root, &[], b"").unwrap();
        assert_eq!(fs::read(path).unwrap(), labels);
    }

    #[rstest]
    fn an_estimator_without_a_fit_does_not_build() {
        let copy = copy(&["p50k_base", REQUEST]);
        let mut inputs = inputs(copy.path());
        inputs.requests.clear();
        let error = build(&inputs).unwrap_err().to_string();
        assert!(error.contains("unknown estimator"), "{error}");
    }

    #[rstest]
    fn a_share_outside_the_limits_does_not_build() {
        let copy = copy(&["llama3", "p50k_base"]);
        let mut lock = read_lock(copy.path());
        lock.fits.insert("p50k_base".into(), "llama3".into());
        write_lock(copy.path(), &lock);
        let error = build_all(copy.path()).unwrap_err().to_string();
        assert!(
            error.contains("p50k_base: [fits] shares the fit of llama3"),
            "{error}"
        );
    }

    #[rstest]
    fn an_unequal_share_publishes_the_donors_weights_under_its_own_id() {
        let copy = copy(&["gemma4-json", "gemma3-sp"]);
        let root = copy.path();
        let mut inputs = inputs(root);
        inputs.lock.fits.remove("gemma3-sp").unwrap();
        inputs.assign().unwrap();
        assert_eq!(inputs.lock.fits["gemma3-sp"], "gemma4-json");
        let files = build(&inputs).unwrap();
        let text = |path| std::str::from_utf8(&files[&path]).unwrap();
        let model = |id| text(generated(id, "model.toml"));
        assert_eq!(model("gemma3-sp"), model("gemma4-json"));
        let report: serde_json::Value =
            serde_json::from_str(text(generated("gemma3-sp", "report.json"))).unwrap();
        let labels = inputs.labels["gemma3-sp"].sha256().unwrap();
        assert_eq!(report["labels_sha256"], *labels);
        let manifest = |id: &str| text(tokenizer_dir(id).join(MANIFEST));
        let pin = |id| manifest(id).split_once("[source]").unwrap().1;
        assert_eq!(pin("gemma3-sp"), pin("gemma4-json"));
        assert_eq!(
            gated_mape(&files[&generated("gemma3-sp", "report.json")])
                .unwrap()
                .0,
            "validation"
        );
    }

    #[rstest]
    fn a_new_tokenizer_is_published_and_leaves_the_others_alone() {
        let copy = copy(&["llama3", "p50k_base"]);
        let root = copy.path();
        train_with(root, &[], b"").unwrap();
        let before = contents(root);
        let bytes = byte_level(&[]);
        train_with(root, &["org/Bytes=byte-bpe"], &bytes).unwrap();

        let lock = read_lock(root);
        assert_eq!(lock.fits["byte-bpe"], "byte-bpe");
        assert!(lock.artifact.iter().all(|a| a.tokenizer != "byte-bpe"));
        let lengths: Vec<_> = lock.probes.texts.iter().map(String::len).collect();
        assert_eq!(lock.probes.counts["byte-bpe"], lengths);
        let catalog = ModelCatalog::read(&root.join(FAMILIES)).unwrap();
        let model = ModelId::new("org/Bytes").unwrap();
        let resolved = catalog.resolve_text(model).unwrap();
        assert_eq!(resolved.tokenizer.id().as_str(), "byte-bpe");
        for file in ["model.toml", "golden.toml", "report.json"] {
            assert!(root.join(generated("byte-bpe", file)).is_file());
        }
        let after = contents(root);
        let changed: Vec<_> = before
            .iter()
            .filter(|(path, old)| after[*path] != **old)
            .collect();
        let lock = root.join(FAMILIES).join(LOCK);
        assert!(
            changed.iter().all(|(path, _)| **path == lock),
            "only the probes change"
        );

        // Nothing is left to do, and the same pin is known.
        train_with(root, &["org/Bytes=byte-bpe"], b"unused").unwrap();
        assert_eq!(contents(root), after);
    }

    /// Pins a tokenizer that misses its gate. Returns the path and the text of the family file that
    /// the error suggests.
    fn miss_gate(root: &Path) -> (PathBuf, String) {
        let error = train_with(root, &["org/Letters=letters"], letters()).unwrap_err();
        let message = error.to_string();
        assert!(message.contains("letters: validation MAPE"), "{message}");
        let Error::Several(mut errors) = error else {
            panic!("{message}")
        };
        let Some(Error::NewGate { path, file, .. }) = errors.pop() else {
            panic!("{message}")
        };
        assert!(errors.is_empty(), "{message}");
        (path, file)
    }

    #[rstest]
    fn a_missed_gate_changes_nothing() {
        let copy = copy(&["p50k_base"]);
        let root = copy.path();
        let before = contents(root);
        miss_gate(root);
        assert_eq!(contents(root), before);
        train_with(root, &[], b"").unwrap();
        assert!(root.join(generated("p50k_base", "model.toml")).is_file());
        assert!(!read_lock(root).fits.contains_key("letters"));
    }

    #[rstest]
    fn the_suggested_exclusion_keeps_the_labels_without_a_fit() {
        let copy = copy(&["p50k_base"]);
        let root = copy.path();
        let (path, file) = miss_gate(root);
        assert_eq!(path, Path::new(FAMILIES).join("wordlevel/letters.toml"));
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &file).unwrap();
        cache(root, letters());
        train_with(root, &[], b"").unwrap();

        let catalog = ModelCatalog::read(&root.join(FAMILIES)).unwrap();
        let reason = catalog.get("letters").unwrap().exclude.as_ref().unwrap();
        assert!(reason.starts_with("Validation error is "), "{reason}");
        assert!(root.join(labels::file("letters")).is_file());
        assert!(!root.join(tokenizer_dir("letters")).exists());
        let fits: Vec<_> = read_lock(root).fits.into_keys().collect();
        assert_eq!(fits, ["p50k_base"]);

        // Without the exclusion, the tokenizer already has a family file, so none is suggested.
        let line = file.lines().find(|line| line.starts_with("exclude"));
        fs::write(&path, file.replace(line.unwrap(), "")).unwrap();
        let error = train_with(root, &[], b"").unwrap_err();
        assert!(
            matches!(&error, Error::Several(errors)
            if matches!(errors[..], [Error::Gate { .. }])),
            "{error}"
        );
    }

    #[rstest]
    fn an_alternate_corpus_relabels_local_tokenizers_and_keeps_provider_fits() {
        let copy = copy(&["grok-4.7", "p50k_base", REQUEST]);
        let root = copy.path();
        train_with(root, &[], b"").unwrap();
        // Claude also counted a text that this corpus lacks.
        let request = root.join(TOKENIZERS).join(REQUEST);
        let counts = fs::read_to_string(request.join(COUNTS)).unwrap();
        let extended = counts.replacen('{', &format!("{{\"{}\": 1,", "f".repeat(64)), 1);
        fs::write(request.join(COUNTS), &extended).unwrap();
        for file in [MANIFEST, "generated/model.toml"] {
            let text = fs::read_to_string(request.join(file)).unwrap();
            let pin = |counts: &str| dataset::sha256_hex(counts.as_bytes());
            let text = text.replace(&pin(&counts), &pin(&extended));
            fs::write(request.join(file), text).unwrap();
        }
        let before = contents(root);
        // The same rows under another digest.
        let other = || {
            let mut corpus = dataset::committed().unwrap();
            corpus.sha256 = "0".repeat(64);
            corpus
        };
        let error = train(root, other(), false, &[], &no_hub).unwrap_err();
        assert!(
            error.to_string().contains("collect_hosted.py grok-4.7"),
            "{error}"
        );
        assert_eq!(contents(root), before);

        train(root, other(), true, &[], &no_hub).unwrap();
        let after = contents(root);
        let hosted = root.join(TOKENIZERS).join("grok-4.7");
        let kept = |path: &Path| path.starts_with(&hosted) || path.starts_with(&request);
        let kept = before.iter().filter(|(path, _)| kept(path));
        assert_eq!(kept.clone().count(), 9);
        for (path, old) in kept {
            assert!(after[path] == *old, "{path:?}");
        }
        let labels = |id: &str| Labels::read(&root.join(labels::file(id))).unwrap();
        labels("p50k_base").check(&other()).unwrap();
        assert!(labels("grok-4.7").check(&other()).is_err());
    }

    #[rstest]
    fn changes_name_decisions_errors_and_removals() {
        let copy = tempfile::tempdir().unwrap();
        let root = copy.path();
        let raw = |validation: f64| {
            let split = |mape| serde_json::json!({"all": {"mape": mape}});
            serde_json::json!({"test": split(0.5), "validation": split(validation)}).to_string()
        };
        let request = r#"{"calibration":{"all":{"mape":0.4}},"test":{"all":{"mape":0.07}}}"#;
        for (id, old) in [
            ("a", &*raw(0.12)),
            ("c", "same"),
            ("d", "<<<<<<< conflict"),
            ("e", "old"),
        ] {
            let report = root.join(generated(id, "report.json"));
            fs::create_dir_all(report.parent().unwrap()).unwrap();
            fs::write(report, old).unwrap();
        }
        let files = [
            ("a", "model.toml", request),
            ("a", "report.json", &*raw(0.11)),
            ("b", "report.json", request),
            ("c", "report.json", "same"),
            ("d", "report.json", request),
        ];
        let files = files
            .map(|(id, file, text)| (generated(id, file), text.into()))
            .into();
        let decided = [
            ("b".into(), "own, no other fit".into()),
            ("f".into(), "from a: equal counts".into()),
        ];
        assert_eq!(
            changes(root, &files, decided.into()).unwrap(),
            [
                "a  refit  validation 12.00% -> 11.00%",
                "b  own, no other fit  test 7.00%",
                "d  report only  test 7.00%",
                "f  from a: equal counts",
                &format!("removed {TOKENIZERS}/e"),
                "5 paths changed",
            ]
        );
        assert_eq!(changes(root, &files, BTreeMap::new()).unwrap().len(), 5);
        write(root, &files).unwrap();
        assert_eq!(
            changes(root, &files, BTreeMap::new()).unwrap(),
            ["no fit or label changed"]
        );
    }
}
