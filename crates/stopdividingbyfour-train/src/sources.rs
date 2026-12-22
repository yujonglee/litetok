//! Extend the reviewed source lock. Network access is confined to new pins.
use std::{collections::BTreeMap, fs, io::Write, path::Path};

use fs2::FileExt;
use serde::Deserialize;
use stopdividingbyfour_registry::{
    sources::{repository, tokenizer_json, Artifact, MatchReason, Probes, SourceLock, LOCK},
    LabelSource, ModelCatalog, ModelResolver,
};

use crate::{
    counts::{raw_counts, HuggingFace},
    dataset::{self, sha256_hex},
    error::{Error, Result},
    labels,
};

fn checkpoint(repo: &str) -> Result<(String, Vec<u8>)> {
    let checkpoint = stopdividingbyfour_tokenizers::hub::Checkpoint::fetch(repo)?;
    Ok((checkpoint.revision, checkpoint.bytes))
}

#[derive(Deserialize)]
pub(crate) struct Reference {
    tokenizer_id: String,
    source: LabelSource,
    corpus_sha256: String,
    fixtures_sha256: String,
    pub(crate) counts: BTreeMap<String, Vec<usize>>,
}

fn corpus() -> Result<dataset::Corpus> {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    let source = dataset::source(None, &data.join("corpus"))?;
    dataset::load(source.as_ref(), None)
}

impl Reference {
    fn parse(path: &Path, bytes: &[u8], corpus: &dataset::Corpus) -> Result<Self> {
        let reference: Reference = serde_json::from_slice(bytes)?;
        if reference.corpus_sha256 != corpus.sha256
            || reference.fixtures_sha256 != sha256_hex(include_bytes!("../data/fixtures.jsonl"))
        {
            if matches!(reference.source, LabelSource::RawTextCounts { .. }) {
                return Err(Error::UnmeasuredCorpus(reference.tokenizer_id));
            }
            return Err(Error::Discovery(format!(
                "stale labels in {}",
                path.display()
            )));
        }
        if path
            .file_stem()
            .is_none_or(|stem| stem != reference.tokenizer_id.as_str())
            || reference.counts.len() != corpus.splits().count()
            || corpus.splits().any(|(split, rows)| {
                reference
                    .counts
                    .get(split)
                    .is_none_or(|values| values.len() != rows.len())
            })
        {
            return Err(Error::Discovery(format!(
                "stale labels in {}",
                path.display()
            )));
        }
        Ok(reference)
    }

    pub(crate) fn hosted(
        entry: &stopdividingbyfour_registry::Entry,
        corpus: &dataset::Corpus,
    ) -> Result<(Self, Vec<u8>)> {
        let id = entry.id();
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("data/labels/{id}.json"));
        let bytes = fs::read(&path)?;
        if sha256_hex(&bytes) != entry.source.sha256() {
            return Err(Error::Discovery(format!(
                "raw counts digest mismatch for {id}"
            )));
        }
        let labels = Self::parse(&path, &bytes, corpus)?;
        if !matches!((&entry.source, &labels.source),
                (stopdividingbyfour_registry::Source::RawTextCounts { model, .. },
                 LabelSource::RawTextCounts { model: measured }) if model == measured)
            || corpus.splits().any(|(split, rows)| {
                rows.iter()
                    .zip(&labels.counts[split])
                    .any(|(row, &n)| n > row.raw().len() || (n == 0 && !row.text.is_empty()))
            })
        {
            return Err(Error::Discovery(format!(
                "invalid pinned raw counts for {id}"
            )));
        }
        Ok((labels, bytes))
    }
}

fn references(corpus: &dataset::Corpus) -> Result<Vec<Reference>> {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    let mut references = Vec::new();
    for entry in fs::read_dir(data.join("labels"))? {
        let path = entry?.path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        references.push(Reference::parse(&path, &fs::read(&path)?, corpus)?);
    }
    Ok(references)
}

// Include every fixture. Add the shortest distinguishing text for each pair
// of references still tied, keeping on-demand discovery independent of training data.
fn probes() -> Result<Probes> {
    let corpus = corpus()?;
    let references = references(&corpus)?;
    let mut probes = Probes::default();
    let mut rows = Vec::new();
    for (split, samples) in corpus.splits() {
        for (i, sample) in samples.iter().enumerate() {
            rows.push((split, i, sample));
        }
    }
    rows.sort_by_key(|(_, _, sample)| (!sample.domain.starts_with("fixture-"), sample.text.len()));
    let mut groups = vec![(0..references.len()).collect::<Vec<_>>()];
    for (split, i, sample) in rows {
        let count = |index: usize| references[index].counts[split][i];
        if !sample.domain.starts_with("fixture-")
            && !groups
                .iter()
                .any(|group| group.iter().any(|&j| count(j) != count(group[0])))
        {
            continue;
        }
        probes.texts.push(sample.text.clone());
        for (j, reference) in references.iter().enumerate() {
            probes
                .counts
                .entry(reference.tokenizer_id.clone())
                .or_default()
                .push(count(j));
        }
        let mut next = Vec::new();
        for group in groups {
            let mut by_count = BTreeMap::<usize, Vec<usize>>::new();
            for j in group {
                by_count.entry(count(j)).or_default().push(j);
            }
            next.extend(by_count.into_values().filter(|group| group.len() > 1));
        }
        groups = next;
    }
    Ok(probes)
}

fn candidates(root: &Path, tokenizer: tokenizers::Tokenizer) -> Result<Vec<String>> {
    let corpus = corpus()?;
    let family = labels::family(&tokenizer);
    let counts = raw_counts(&corpus, &HuggingFace(tokenizer))?;
    let mut matches = Vec::new();
    for reference in references(&corpus)? {
        let id = reference.tokenizer_id;
        if root
            .join(family.as_str())
            .join(format!("{id}.toml"))
            .is_file()
            && counts.len() == reference.counts.len()
            && counts
                .iter()
                .all(|(split, values)| reference.counts.get(*split) == Some(values))
        {
            matches.push(id);
        }
    }
    matches.sort();
    Ok(matches)
}

fn select(
    name: &str,
    sha: &str,
    matches: &[String],
    choice: Option<&str>,
) -> Result<(String, MatchReason)> {
    if let Some(id) = choice {
        if !matches.iter().any(|candidate| candidate == id) {
            return Err(Error::Discovery(format!(
                "{name}: {id} does not match the raw counts"
            )));
        }
        return Ok((id.into(), MatchReason::Explicit));
    }
    match matches {
        [] => Ok((format!("hf-{sha}"), MatchReason::ExactOnly)),
        [id] => Ok((id.clone(), MatchReason::MatchingRawCounts)),
        _ => Err(Error::Discovery(format!(
            "{name}: specify REPO=TOKENIZER, matches {matches:?}"
        ))),
    }
}

fn classify(root: &Path, name: &str, bytes: &[u8], choice: Option<&str>) -> Result<Artifact> {
    let sha256 = sha256_hex(bytes);
    let tokenizer = labels::raw_tokenizer(name, bytes)?;
    let family = labels::family(&tokenizer);
    let matches = candidates(root, tokenizer)?;
    let (tokenizer, reason) = select(name, &sha256, &matches, choice)?;
    Ok(Artifact {
        sha256,
        family,
        tokenizer,
        reason,
        controls_sha256: None,
        checkpoints: BTreeMap::new(),
    })
}

// Only newly assigned files require downloads. A changed corpus, reference or
// counting convention invalidates the previous comparison.
fn measure_reuse(lock: &mut SourceLock, catalog: &ModelCatalog, cache: &Path) -> Result<()> {
    use stopdividingbyfour_registry::{EstimatorAssignment, Registry};
    let corpus = corpus()?;
    let weights = Registry::read(Registry::bundled_dir())?;
    let references = references(&corpus)?;
    let mut measured = BTreeMap::new();
    for (sha, entry, pins) in catalog.tokenizer_files() {
        let Some(id) = catalog.estimator(entry.id()) else {
            continue;
        };
        let id = id.as_str();
        let missing = || Error::Discovery(format!("missing reference for {id}"));
        let source = &weights.get(id).ok_or_else(missing)?.source;
        let reference = references
            .iter()
            .find(|r| r.tokenizer_id == id)
            .ok_or_else(missing)?;
        let digest = sha256_hex(&serde_json::to_vec(&(
            "raw-v1",
            source.sha256(),
            &reference.corpus_sha256,
            &reference.fixtures_sha256,
            &reference.counts,
        ))?);
        let key = match source {
            stopdividingbyfour_registry::Source::Tiktoken { encoding, .. } => encoding,
            _ => source.sha256(),
        };
        measured.insert(key.to_owned(), digest.clone());
        if sha != key && lock.raw_counts.get(sha) != Some(&digest) {
            let urls = pins
                .iter()
                .filter_map(|pin| match pin {
                    LabelSource::HuggingFace {
                        repo,
                        revision,
                        file,
                        ..
                    } => Some(format!(
                        "https://huggingface.co/{repo}/resolve/{revision}/{file}"
                    )),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let bytes = stopdividingbyfour_tokenizers::fetch_from_mirrors(cache, &urls, sha)?;
            let tokenizer = labels::raw_tokenizer(entry.id().as_str(), &bytes)?;
            let counts = raw_counts(&corpus, &HuggingFace(tokenizer))?;
            if counts
                .iter()
                .any(|(split, counts)| reference.counts.get(*split) != Some(counts))
            {
                return Err(Error::Discovery(format!(
                    "{sha}: counts disagree with {id}"
                )));
            }
            println!("verified {sha} against {id}");
        }
        measured.insert(sha.to_owned(), digest);
    }
    lock.raw_counts = measured;
    Ok(())
}

fn update(
    root: &Path,
    pins: &[String],
    fetch: impl Fn(&str) -> Result<(String, Vec<u8>)>,
) -> Result<()> {
    let cache = Path::new(env!("CARGO_MANIFEST_DIR")).join("cache");
    fs::create_dir_all(&cache)?;
    let guard = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(cache.join("sources.lock"))?;
    guard.lock_exclusive()?;
    let mut lock = SourceLock::read(root)?;
    lock.probes = probes()?;
    let catalog = ModelCatalog::for_measurement(root, lock.clone())?;
    for pin in pins {
        let (repo, choice) = pin
            .split_once('=')
            .map_or((pin.as_str(), None), |(repo, id)| (repo, Some(id)));
        if !repository(repo) {
            return Err(Error::Discovery(format!("invalid Hub repository {repo}")));
        }
        // The catalog includes inline sources. The in-progress lock also includes
        // repositories pinned earlier in this invocation.
        let existing = catalog.exact(repo);
        if existing.is_some()
            && !catalog.checkpoints(repo).iter().any(|pin| {
                matches!(pin, LabelSource::HuggingFace { repo: pinned, file, .. }
                if pinned == repo && tokenizer_json(file))
            })
        {
            return Err(Error::Discovery(format!(
                "{repo} already has a model declaration without a tokenizer.json pin"
            )));
        }
        let existing = existing.map(|id| id.as_str()).or_else(|| {
            lock.artifact
                .iter()
                .find(|a| a.checkpoints.contains_key(repo))
                .map(|a| a.tokenizer.as_str())
        });
        if let Some(known) = existing {
            if choice.is_some_and(|id| id != known) {
                return Err(Error::Discovery(format!(
                    "{repo} already pinned to {known}"
                )));
            }
            continue;
        }
        let (revision, bytes) = fetch(repo)?;
        let hash = sha256_hex(&bytes);
        if catalog.by_fingerprint(&hash).is_none()
            && !lock.artifact.iter().any(|a| a.sha256 == hash)
        {
            fs::write(cache.join(&hash), &bytes)?;
        }
        let artifact = match lock.artifact.iter_mut().find(|a| a.sha256 == hash) {
            Some(known) => known,
            None => {
                let new = match catalog.by_fingerprint(&hash) {
                    Some(entry) => Artifact {
                        tokenizer: entry.id().to_string(),
                        family: entry.family(),
                        sha256: hash,
                        reason: MatchReason::Fingerprint,
                        controls_sha256: None,
                        checkpoints: BTreeMap::new(),
                    },
                    None => classify(root, repo, &bytes, choice)?,
                };
                lock.artifact.push(new);
                lock.artifact.last_mut().unwrap()
            }
        };
        if choice.is_some_and(|id| id != artifact.tokenizer) {
            return Err(Error::Discovery(format!(
                "{repo} already matches {}",
                artifact.tokenizer
            )));
        }
        artifact.checkpoints.insert(repo.to_owned(), revision);
    }
    lock.artifact.sort_by(|a, b| a.sha256.cmp(&b.sha256));
    // Resolve new pins together with inline sources before comparing their bytes.
    let merged = ModelCatalog::for_measurement(root, lock.clone())?;
    measure_reuse(&mut lock, &merged, &cache)?;
    let content = toml::to_string(&lock)?;
    ModelCatalog::from_lock(root, lock)?.validate_estimators(
        &stopdividingbyfour_registry::Registry::read(
            stopdividingbyfour_registry::Registry::bundled_dir(),
        )?,
    )?;
    let mut tmp = tempfile::NamedTempFile::new_in(root)?;
    tmp.write_all(content.as_bytes())?;
    tmp.persist(root.join(LOCK)).map_err(|e| e.error)?;
    Ok(())
}

pub fn generate(pins: &[String]) -> Result<()> {
    update(ModelCatalog::bundled_dir(), pins, checkpoint)
}

pub fn identify(path: &Path) -> Result<()> {
    let root = ModelCatalog::bundled_dir();
    let catalog = ModelCatalog::read(root)?;
    let bytes = fs::read(path)?;
    let (family, id, reason) = if let Some(entry) = catalog.identify(&bytes) {
        (entry.family(), entry.id().to_string(), "sha256")
    } else {
        let artifact = classify(root, &path.display().to_string(), &bytes, None)?;
        let reason = if artifact.reason == MatchReason::ExactOnly {
            "exact_only"
        } else {
            "matching_raw_counts"
        };
        (artifact.family, artifact.tokenizer, reason)
    };
    let estimator = catalog
        .get(&id)
        .filter(|entry| reason == "sha256" || entry.matches_raw_counts())
        .and_then(|entry| entry.estimator.as_ref());
    println!(
        "{}",
        serde_json::json!({"family":family, "tokenizer":id, "reason":reason, "estimator":estimator})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use stopdividingbyfour_registry::ModelId;

    #[test]
    fn changed_corpus_skips_pinned_counts_only_in_all_batches() {
        let mut corpus = corpus().unwrap();
        corpus.sha256 = "0".repeat(64);
        let registry = stopdividingbyfour_registry::Registry::read(
            stopdividingbyfour_registry::Registry::bundled_dir(),
        )
        .unwrap();
        let entry = registry.get("grok-4.7").unwrap();
        let labels = || Reference::hosted(entry, &corpus);
        assert!(crate::skip_unmeasured(labels(), true).unwrap().is_none());
        assert!(matches!(
            crate::skip_unmeasured(labels(), false),
            Err(Error::UnmeasuredCorpus(_))
        ));
        let corrupt = Err::<(), _>(Error::Discovery("invalid digest".into()));
        assert!(crate::skip_unmeasured(corrupt, true).is_err());
    }

    #[test]
    fn ambiguous_counts_require_a_matching_choice() {
        let ids = ["one".into(), "two".into()];
        assert!(select("org/model", "sha", &ids, None).is_err());
        assert!(select("org/model", "sha", &ids, Some("other")).is_err());
        assert_eq!(
            select("org/model", "sha", &ids, Some("two")).unwrap(),
            ("two".into(), MatchReason::Explicit)
        );
        assert_eq!(
            select("org/model", "sha", &ids[..1], None).unwrap(),
            ("one".into(), MatchReason::MatchingRawCounts)
        );
    }

    #[test]
    fn new_rules_validate_against_regenerated_probes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("bpe")).unwrap();
        fs::write(
            root.join("bpe/llama3.toml"),
            r#"evidence = "documented"
[[source]]
kind = "provider"
reference = "https://example.com"
models = ["test"]
"#,
        )
        .unwrap();
        fs::write(
            root.join("sources.toml"),
            r#"[[source]]
kind = "huggingface"
model_type = "llama"
vocab_size = 128256
tokenizer = "llama3"
"#,
        )
        .unwrap();
        fs::write(root.join(LOCK), "artifact = []").unwrap();
        update(root, &[], |_| panic!("unexpected fetch")).unwrap();
        assert!(!ModelCatalog::read(root).unwrap().probe_texts().is_empty());
    }

    #[test]
    fn a_documented_alias_is_not_a_tokenizer_pin() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("bytes")).unwrap();
        fs::write(
            root.join("bytes/byt5.toml"),
            r#"evidence = "documented"
[[source]]
kind = "provider"
reference = "https://huggingface.co/docs/transformers/model_doc/byt5"
models = ["google/byt5-small"]
"#,
        )
        .unwrap();
        let err = update(root, &["google/byt5-small".into()], |_| {
            panic!("unexpected fetch")
        })
        .unwrap_err();
        assert!(err.to_string().contains("without a tokenizer.json pin"));
        assert!(!root.join(LOCK).exists());
    }

    #[test]
    fn inline_pins_keep_their_full_corpus_evidence() {
        let bundled = ModelCatalog::bundled_dir();
        let mut lock = SourceLock::read(bundled).unwrap();
        let file = lock
            .artifact
            .iter()
            .find(|a| a.tokenizer == "cl100k_base")
            .unwrap();
        let sha = file.sha256.clone();
        let expected = lock.raw_counts[&sha].clone();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("bpe")).unwrap();
        let family = "bpe/cl100k_base.toml";
        let mut manifest = fs::read_to_string(bundled.join(family)).unwrap();
        manifest.push_str(&format!(
            r#"
[[source]]
kind = "huggingface"
file = "custom/v2.json"
sha256 = "{sha}"
[source.checkpoints]
"org/inline" = "{}"
"#,
            "a".repeat(40)
        ));
        fs::write(root.join(family), manifest).unwrap();
        lock.artifact.clear();
        fs::write(root.join(LOCK), toml::to_string(&lock).unwrap()).unwrap();
        update(root, &[], |_| panic!("unexpected download")).unwrap();
        let updated = SourceLock::read(root).unwrap();
        assert_eq!(updated.raw_counts[&sha], expected);
        assert!(updated.artifact.is_empty());
    }

    #[test]
    fn inline_pins_and_their_mirrors_share_a_fingerprint() {
        check_inline_mirror("tokenizer.json");
        check_inline_mirror("tokenizer-compat/tokenizer.json");
        check_inline_mirror("custom/v2.json");
    }

    fn check_inline_mirror(file: &str) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("bpe")).unwrap();
        let bytes = b"existing file";
        fs::write(
            root.join("bpe/example.toml"),
            format!(
                r#"evidence = "file"
[[source]]
kind = "huggingface"
file = "{file}"
sha256 = "{}"
[source.checkpoints]
"org/original" = "{}"
"#,
                sha256_hex(bytes),
                "a".repeat(40)
            ),
        )
        .unwrap();
        let pins = ["org/original".into(), "org/mirror".into()];
        update(root, &pins, |repo| {
            assert_eq!(repo, "org/mirror");
            Ok(("b".repeat(40), bytes.to_vec()))
        })
        .unwrap();
        let catalog = ModelCatalog::read(root).unwrap();
        assert_eq!(catalog.exact("org/mirror").unwrap().as_str(), "example");
        assert_eq!(catalog.exact("org/original"), catalog.exact("org/mirror"));
        let defaults = &catalog.get("example").unwrap().default_sources;
        assert_eq!(defaults.len(), 2);
        for (repo, path) in [("org/original", file), ("org/mirror", "tokenizer.json")] {
            let pin = catalog.checkpoints(repo).iter().find(|pin| {
                matches!(pin, LabelSource::HuggingFace { repo: pinned, file, .. }
                    if pinned == repo && file == path)
            });
            assert!(defaults.contains(pin.unwrap()));
        }
        update(root, &pins, |_| panic!("unexpected fetch")).unwrap();
        assert!(update(root, &["org/original=other".into()], |_| panic!(
            "unexpected fetch"
        ))
        .is_err());
    }

    #[test]
    fn new_sources_share_identical_artifacts_and_regenerate_offline() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let pins = ["org/a".into(), "org/b".into()];
        let bytes = br#"{"version":"1.0","pre_tokenizer":{"type":"WhitespaceSplit"},"model":{"type":"WordLevel","vocab":{"[UNK]":0,"hello":1},"unk_token":"[UNK]"}}"#;
        std::thread::scope(|scope| {
            for pin in &pins {
                scope.spawn(move || {
                    update(root, std::slice::from_ref(pin), |_| {
                        Ok(("a".repeat(40), bytes.to_vec()))
                    })
                    .unwrap();
                });
            }
        });
        let catalog = ModelCatalog::read(root).unwrap();
        let entry = catalog.identify(bytes).unwrap();
        assert_eq!(entry.kind, "wordlevel");
        assert!(entry.estimator.is_none());
        let resolved = catalog
            .resolve_text(ModelId::new("org/a").unwrap())
            .unwrap();
        assert_eq!(resolved.tokenizer.id(), entry.id());
        assert_eq!(resolved.sources.len(), 2);
        assert_eq!(resolved.reason, MatchReason::ExactOnly);
        let before = fs::read(root.join(LOCK)).unwrap();
        update(root, &pins, |_| panic!("unexpected network request")).unwrap();
        assert_eq!(before, fs::read(root.join(LOCK)).unwrap());
        let pins = ["org/c".into()];
        assert!(update(root, &pins, |_| Ok(("b".repeat(40), b"broken".to_vec()))).is_err());
        assert_eq!(before, fs::read(root.join(LOCK)).unwrap());
    }
}
