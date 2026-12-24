//! Pins Hub repositories, and keeps the evidence that every pinned file of a tokenizer has the
//! counts of its labels.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use rayon::prelude::*;
use stopdividingbyfour_registry::{
    sources::{repository, Artifact, MatchReason, Probes, SourceLock},
    CatalogEntry, LabelSource, ModelCatalog, ModelResolver, TokenizerFamily,
};
use stopdividingbyfour_tokenizers::{hub::Checkpoint, pinned_timeouts};

use crate::{
    cli::Pin,
    counts,
    dataset::{sha256_hex, Corpus},
    error::{all, Error, Result},
    labels::Labels,
    workspace::Inputs,
};

/// A tokenizer file at a repository's current revision.
pub struct HubFile {
    pub revision: String,
    /// Its path in the repository.
    pub file: &'static str,
    pub bytes: Vec<u8>,
}

/// Looks up the tokenizer file of a repository.
pub type Hub<'a> = &'a dyn Fn(&str) -> Result<HubFile>;

/// Downloads the tokenizer file of a public repository.
pub fn fetch(repo: &str) -> Result<HubFile> {
    let checkpoint = Checkpoint::fetch(repo, &["tokenizer.json", "tekken.json"], pinned_timeouts)
        .map_err(|error| refuse(repo, unavailable(&error)))?;
    Ok(HubFile {
        revision: checkpoint.revision,
        file: checkpoint.file,
        bytes: checkpoint.bytes,
    })
}

/// Says why a repository's tokenizer file cannot be used.
fn unavailable(error: &stopdividingbyfour_tokenizers::Error) -> String {
    if matches!(
        error,
        stopdividingbyfour_tokenizers::Error::RestrictedCheckpoint
    ) {
        return "is gated or private; use a public mirror".into();
    }
    match error.status() {
        Some((url, 404)) if url.ends_with("/tekken.json") => {
            "has no tokenizer.json or tekken.json; for another tokenizer file, write a family file"
                .into()
        }
        Some((_, 404)) => "no public repository has this ID, which is case-sensitive".into(),
        // The Hub answers an anonymous request for an unknown repository with 401.
        Some((_, 401)) => {
            "no public repository has this ID, which is case-sensitive, or HF_TOKEN is invalid"
                .into()
        }
        _ => error.to_string(),
    }
}

fn refuse(repo: &str, reason: impl Into<String>) -> Error {
    Error::Pin {
        repo: repo.to_owned(),
        reason: reason.into(),
    }
}

/// Checks everything about `pins` that needs no download. A new ID also names a directory and a
/// Cargo feature, where `-` and `_` are the same.
pub fn check_pins(catalog: &ModelCatalog, pins: &[Pin]) -> Result<()> {
    let feature = |id: &str| id.replace('-', "_");
    let valid = |id: &str| {
        !id.is_empty()
            && !id.starts_with(['.', '-'])
            && id
                .bytes()
                .all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-'))
    };
    let mut features: BTreeMap<String, String> = catalog
        .entries()
        .map(|entry| (feature(entry.id().as_str()), entry.id().to_string()))
        .collect();
    let checks = pins.iter().map(|Pin { repo, id }| {
        if !repository(repo) {
            return Err(refuse(repo, "expected OWNER/REPO[=TOKENIZER_ID]"));
        }
        let Some(id) = id.as_ref().filter(|id| catalog.get(id).is_none()) else {
            return Ok(());
        };
        if !valid(id) {
            return Err(refuse(
                repo,
                format!(
                    "{id:?} is not a tokenizer ID: use lowercase letters, digits, `_`, `.` and `-`"
                ),
            ));
        }
        let other = features.entry(feature(id)).or_insert_with(|| id.clone());
        if other != id {
            return Err(refuse(
                repo,
                format!("{id} would have the same Cargo feature as {other}"),
            ));
        }
        Ok(())
    });
    all(checks.collect::<Vec<_>>()).map(drop)
}

/// The family file of a new tokenizer, relative to the family directories' parent.
pub fn family_path(family: TokenizerFamily, id: &str) -> PathBuf {
    Path::new(family.as_str()).join(format!("{id}.toml"))
}

/// The family file of a tokenizer that is known from one Hub file. `exclude` says why it has
/// no fit.
pub fn family_file(source: &LabelSource, exclude: Option<&str>) -> Option<String> {
    let LabelSource::HuggingFace {
        repo,
        revision,
        file,
        sha256,
    } = source
    else {
        return None;
    };
    let exclude = exclude.map_or(String::new(), |reason| format!("exclude = \"{reason}\"\n"));
    Some(format!(
        r#"evidence = "measured"
label_source = "{repo}"
{exclude}
[[source]]
kind = "huggingface"
file = "{file}"
sha256 = "{sha256}"

[source.checkpoints]
"{repo}" = "{revision}"
"#
    ))
}

/// Pins each repository to the tokenizer that it already equals, or adds a new tokenizer with the
/// given ID. Describes what happened to each one.
pub fn pin(inputs: &mut Inputs, pins: &[Pin], hub: Hub) -> Result<Vec<String>> {
    let mut results = Vec::new();
    for pin in pins {
        results.push(pin_repository(inputs, pin, hub));
    }
    let lines = all(results)?;
    inputs.lock.artifact.sort_by(|a, b| a.sha256.cmp(&b.sha256));
    Ok(lines)
}

fn pin_repository(inputs: &mut Inputs, Pin { repo, id }: &Pin, hub: Hub) -> Result<String> {
    let catalog = inputs.catalog()?;
    let choice = id.as_deref();
    if let Some(known) = catalog.exact(repo) {
        return pinned_repository(&catalog, repo, known.as_str(), choice);
    }

    let HubFile {
        revision,
        file,
        bytes,
    } = hub(repo)?;
    let sha256 = sha256_hex(&bytes);
    let artifact = |entry: &CatalogEntry, reason| Artifact {
        tokenizer: entry.id().to_string(),
        family: entry.family(),
        file: file.to_owned(),
        sha256: sha256.clone(),
        reason,
        controls_sha256: None,
        checkpoints: [(repo.clone(), revision.clone())].into(),
    };
    if let Some(entry) = catalog.by_fingerprint(&sha256) {
        let id = entry.id();
        if choice.is_some_and(|choice| choice != id.as_str()) {
            return Err(refuse(repo, format!("has the same tokenizer file as {id}")));
        }
        attach(&mut inputs.lock, artifact(entry, MatchReason::Fingerprint));
        return Ok(format!("{repo}  attached to {id} (same tokenizer file)"));
    }

    let (family, counter) = counts::hub_counter(repo, file, &bytes)?;
    let source = LabelSource::HuggingFace {
        repo: repo.clone(),
        revision: revision.clone(),
        file: file.to_owned(),
        sha256: sha256.clone(),
    };
    let name = choice.unwrap_or(repo);
    let labels = Labels::measure(name, &source, counter.as_ref(), &inputs.corpus)?;
    let counted = match_counts(&catalog, &inputs.labels, family, &labels, repo, choice);
    match counted.map_err(|reason| refuse(repo, reason))? {
        CountMatch::Known(entry, reason) => {
            attach(&mut inputs.lock, artifact(entry, reason));
            inputs.lock.raw_counts.insert(sha256, labels.digest()?);
            Ok(format!("{repo}  attached to {} (equal counts)", entry.id()))
        }
        CountMatch::New(id) => {
            let text = family_file(&source, None).expect("a Hub file");
            inputs.families.insert(family_path(family, id), text);
            inputs.labels.insert(id.to_owned(), labels);
            Ok(format!("{repo}  added as {id}"))
        }
    }
}

/// Checks a pin of a repository that the catalog maps to `known` already.
fn pinned_repository(
    catalog: &ModelCatalog,
    repo: &str,
    known: &str,
    choice: Option<&str>,
) -> Result<String> {
    let entry = catalog.get(known).expect("a declared tokenizer");
    let pinned = catalog.checkpoints(repo).iter().any(|pin| {
        matches!(pin, LabelSource::HuggingFace { repo: pinned, .. } if pinned == repo)
            && entry.tokenizer_file(pin).is_some()
    });
    if !pinned {
        let reason = format!("is a model of {known}, but no tokenizer file is pinned for it");
        return Err(refuse(repo, reason));
    }
    if choice.is_some_and(|id| id != known) {
        return Err(refuse(repo, format!("already pinned to {known}")));
    }
    Ok(format!("{repo}  already pinned to {known}"))
}

/// Adds an artifact to the lock, or only its checkpoints if the file is there already.
fn attach(lock: &mut SourceLock, artifact: Artifact) {
    let known = lock
        .artifact
        .iter_mut()
        .find(|known| known.sha256 == artifact.sha256 && known.file == artifact.file);
    match known {
        Some(known) => known.checkpoints.extend(artifact.checkpoints),
        None => lock.artifact.push(artifact),
    }
}

/// What the counts of a file that no tokenizer pins say about it.
enum CountMatch<'a> {
    Known(&'a CatalogEntry, MatchReason),
    New(&'a str),
}

/// Finds the tokenizer with the same algorithm and counts as `counted`. Of several, it is the one
/// whose fit they all publish. A file without one needs a new ID as its `choice`. Returns the
/// reason if the pin has to be refused.
fn match_counts<'a>(
    catalog: &'a ModelCatalog,
    labels: &BTreeMap<String, Labels>,
    family: TokenizerFamily,
    counted: &Labels,
    repo: &str,
    choice: Option<&'a str>,
) -> Result<CountMatch<'a>, String> {
    let mismatch = |entry: &CatalogEntry| {
        let id = entry.id();
        // Raw counts can identify a tokenizer only if it has a fit.
        if let Some(reason) = &entry.exclude {
            return Some(format!("{id} is excluded from fits: {reason}"));
        }
        if entry.family() != family {
            return Some(format!(
                "its algorithm is {family}, but {id} is {}",
                entry.family()
            ));
        }
        match labels.get(id.as_str()) {
            Some(known) if entry.matches_raw_counts() => (known.counts != counted.counts)
                .then(|| format!("its counts differ from those of {id}")),
            _ => Some(format!(
                "{id} has no local labels to compare its counts with"
            )),
        }
    };
    let equal: Vec<_> = catalog
        .entries()
        .filter(|entry| mismatch(entry).is_none())
        .collect();
    let names: Vec<_> = equal.iter().map(|entry| entry.id().as_str()).collect();
    let names = names.join(", ");
    match (choice, equal.as_slice()) {
        (Some(id), []) => match catalog.get(id) {
            Some(entry) => Err(mismatch(entry).expect("no tokenizer matches")),
            None => Ok(CountMatch::New(id)),
        },
        (Some(id), equal) => match equal.iter().find(|entry| entry.id().as_str() == id) {
            Some(entry) => Ok(CountMatch::Known(entry, MatchReason::Explicit)),
            None => Err(format!("its counts equal those of {names}")),
        },
        (None, []) => Err(format!(
            "no equal tokenizer; rerun with {repo}=TOKENIZER_ID"
        )),
        (None, [entry]) => Ok(CountMatch::Known(entry, MatchReason::MatchingRawCounts)),
        (None, equal) => {
            let owns = |owner: &CatalogEntry, entry: &CatalogEntry| {
                let id = entry.estimator_id();
                id.is_some_and(|id| id.as_str() == owner.id().as_str())
            };
            equal
                .iter()
                .find(|owner| equal.iter().all(|entry| owns(owner, entry)))
                .map(|owner| CountMatch::Known(owner, MatchReason::MatchingRawCounts))
                .ok_or_else(|| format!("specify {repo}=TOKENIZER_ID, one of {names}"))
        }
    }
}

/// Texts that tell the labelled tokenizers apart, for matching fine-tunes at run time. Includes
/// every fixture, then the shortest text that separates tokenizers that are still tied.
pub fn probes(corpus: &Corpus, references: &[&Labels]) -> Probes {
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
                .entry(reference.id.clone())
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
    probes
}

/// A pinned file that nobody has counted since the labels of its tokenizer last changed.
struct Unverified<'a> {
    sha256: &'a str,
    entry: &'a CatalogEntry,
    pins: &'a [LabelSource],
    digest: String,
}

/// The count digest of every tokenizer with a fit: one for its label source and one for each of
/// its pinned files. Files without evidence are listed separately.
fn evidence<'a>(
    inputs: &Inputs,
    catalog: &'a ModelCatalog,
) -> Result<(BTreeMap<String, String>, Vec<Unverified<'a>>)> {
    let (mut counted, mut unverified) = (BTreeMap::new(), Vec::new());
    for labels in inputs.labels.values() {
        let Some(key) = labels.source.counts_key() else {
            continue;
        };
        if !inputs.lock.fits.contains_key(&labels.id) {
            continue;
        }
        let digest = labels.digest()?;
        for (sha256, entry, pins) in catalog.tokenizer_files() {
            if entry.id().as_str() != labels.id {
                continue;
            }
            if sha256 == key || inputs.lock.raw_counts.get(sha256) == Some(&digest) {
                counted.insert(sha256.to_owned(), digest.clone());
            } else {
                unverified.push(Unverified {
                    sha256,
                    entry,
                    pins,
                    digest: digest.clone(),
                });
            }
        }
        counted.insert(key.to_owned(), digest);
    }
    Ok((counted, unverified))
}

/// The evidence to publish, or an error for each file without any.
pub fn raw_counts(inputs: &Inputs, catalog: &ModelCatalog) -> Result<BTreeMap<String, String>> {
    let (counted, unverified) = evidence(inputs, catalog)?;
    all(unverified.into_iter().map(|file| {
        Err::<(), _>(Error::UnverifiedFile {
            id: file.entry.id().to_string(),
            sha256: file.sha256.to_owned(),
        })
    }))?;
    Ok(counted)
}

/// Downloads and counts each pinned file without evidence, and records what it finds.
pub fn verify(inputs: &mut Inputs, cache: &Path) -> Result<()> {
    let catalog = inputs.catalog()?;
    let (_, unverified) = evidence(inputs, &catalog)?;
    let corpus = &inputs.corpus;
    let verified: Vec<_> = unverified
        .into_par_iter()
        .map(|file| {
            let id = file.entry.id();
            let counter = counts::file_counter(file.entry, file.pins, cache)?;
            let counts = counts::raw_counts(corpus, counter.as_ref())?;
            if counts != inputs.labels[id.as_str()].counts {
                return Err(Error::OtherCounts {
                    id: id.to_string(),
                    sha256: file.sha256.to_owned(),
                    location: file
                        .pins
                        .first()
                        .and_then(LabelSource::url)
                        .unwrap_or_default(),
                });
            }
            eprintln!("verified {} against {id}", file.sha256);
            Ok((file.sha256.to_owned(), file.digest))
        })
        .collect();
    inputs.lock.raw_counts.extend(all(verified)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::LazyLock};

    use rstest::rstest;
    use stopdividingbyfour_registry::{sources::RULES, ModelId};

    use super::*;
    use crate::{
        dataset, labels,
        testing::*,
        workspace::{train, write, Files, CACHE, FAMILIES},
    };

    fn rare_merge() -> Vec<u8> {
        byte_level(&[("q", "a")])
    }

    /// A workspace with `byte-bpe` and `rare`, which has one more merge and shares its fit.
    fn workspace() -> tempfile::TempDir {
        // Building it runs `train` twice, so the tests copy one.
        static FILES: LazyLock<Files> = LazyLock::new(|| {
            let copy = copy(&[]);
            let root = copy.path();
            train_with(root, &["org/Bytes=byte-bpe"], &byte_level(&[])).unwrap();
            train_with(root, &["org/Rare=rare"], &rare_merge()).unwrap();
            let files = contents(root).into_iter();
            files
                .map(|(path, bytes)| (path.strip_prefix(root).unwrap().to_owned(), bytes))
                .collect()
        });
        let copy = copy(&[]);
        write(copy.path(), &FILES).unwrap();
        copy
    }

    /// The same tokenizer as `bytes` in another file.
    fn respaced(bytes: &[u8]) -> Vec<u8> {
        [bytes, b"\n"].concat()
    }

    fn pin_with(root: &Path, args: &[&str], bytes: &[u8]) -> Result<(Inputs, Vec<String>)> {
        let mut inputs = inputs(root);
        let pins = pins(args);
        check_pins(&inputs.catalog()?, &pins)?;
        let lines = pin(&mut inputs, &pins, &|_| Ok(hub_file(bytes)))?;
        Ok((inputs, lines))
    }

    #[rstest]
    fn known_or_equal_files_attach_and_others_need_an_id() {
        let copy = workspace();
        let root = copy.path();
        let same = byte_level(&[]);
        let equal = respaced(&same);
        let common = byte_level(&[("e", "Ġ")]);

        for (arg, bytes, reason, line) in [
            (
                "org/New",
                &same,
                MatchReason::Fingerprint,
                "org/New  attached to byte-bpe (same tokenizer file)",
            ),
            (
                "org/New=byte-bpe",
                &same,
                MatchReason::Fingerprint,
                "org/New  attached to byte-bpe (same tokenizer file)",
            ),
            (
                "org/New",
                &equal,
                MatchReason::MatchingRawCounts,
                "org/New  attached to byte-bpe (equal counts)",
            ),
            (
                "org/New=byte-bpe",
                &equal,
                MatchReason::Explicit,
                "org/New  attached to byte-bpe (equal counts)",
            ),
        ] {
            let (inputs, lines) = pin_with(root, &[arg], bytes).unwrap();
            assert_eq!(lines, [line]);
            let [artifact] = &inputs.lock.artifact[..] else {
                panic!("{arg}: expected one artifact")
            };
            assert_eq!(artifact.tokenizer, "byte-bpe");
            assert_eq!(artifact.reason, reason, "{arg}");
            assert_eq!(artifact.checkpoints["org/New"], "a".repeat(40));
            assert_eq!(inputs.labels.len(), 2, "{arg} adds no labels");
            crate::workspace::build(&inputs).unwrap();
        }

        for (arg, bytes, expected) in [
            (
                "org/New=rare",
                &same,
                "org/New: has the same tokenizer file as byte-bpe",
            ),
            (
                "org/New=rare",
                &equal,
                "org/New: its counts equal those of byte-bpe",
            ),
            (
                "org/New=other",
                &equal,
                "org/New: its counts equal those of byte-bpe",
            ),
            (
                "org/New=rare",
                &common,
                "org/New: its counts differ from those of rare",
            ),
            (
                "org/New",
                &common,
                "org/New: no equal tokenizer; rerun with org/New=TOKENIZER_ID",
            ),
        ] {
            let error = pin_with(root, &[arg], bytes).err().unwrap();
            assert_eq!(error.to_string(), expected, "{arg}");
        }

        let (inputs, lines) = pin_with(root, &["org/New=common"], &common).unwrap();
        assert_eq!(lines, ["org/New  added as common"]);
        assert!(inputs.lock.artifact.is_empty());
        assert_eq!(
            inputs.families[Path::new("bpe/common.toml")],
            format!(
                r#"evidence = "measured"
label_source = "org/New"

[[source]]
kind = "huggingface"
file = "tokenizer.json"
sha256 = "{}"

[source.checkpoints]
"org/New" = "{}"
"#,
                sha256_hex(&common),
                "a".repeat(40)
            )
        );
    }

    /// Adds a copy of `byte-bpe` with the same counts to the workspace's declarations.
    fn add_equal(inputs: &mut Inputs, id: &str, exclude: Option<&str>) {
        let mut labels = Labels::measure(
            id,
            &inputs.labels["byte-bpe"].source,
            counts::hub_counter("org/x", "tokenizer.json", &byte_level(&[]))
                .unwrap()
                .1
                .as_ref(),
            &inputs.corpus,
        )
        .unwrap();
        labels.source = LabelSource::HuggingFace {
            repo: format!("org/{id}"),
            revision: "b".repeat(40),
            file: "tokenizer.json".into(),
            sha256: sha256_hex(id.as_bytes()),
        };
        let family = family_file(&labels.source, exclude).unwrap();
        inputs
            .families
            .insert(family_path(TokenizerFamily::Bpe, id), family);
        inputs.labels.insert(id.into(), labels);
    }

    #[rstest]
    fn several_equal_tokenizers_need_an_id_or_a_shared_fit() {
        let copy = workspace();
        let attach = |arg: &str, shared: bool| {
            let mut inputs = inputs(copy.path());
            add_equal(&mut inputs, "alias", None);
            if shared {
                let labels = &inputs.labels["alias"];
                let key = labels.source.counts_key().unwrap().to_owned();
                let digest = labels.digest().unwrap();
                inputs.lock.raw_counts.insert(key, digest);
                inputs.lock.fits.insert("alias".into(), "byte-bpe".into());
            }
            let bytes = respaced(&byte_level(&[]));
            pin(&mut inputs, &pins(&[arg]), &|_| Ok(hub_file(&bytes)))?;
            let artifact = inputs.lock.artifact.pop().unwrap();
            Ok::<_, Error>((artifact.tokenizer, artifact.reason))
        };
        assert_eq!(
            attach("org/New", false).unwrap_err().to_string(),
            "org/New: specify org/New=TOKENIZER_ID, one of alias, byte-bpe"
        );
        assert_eq!(
            attach("org/New", true).unwrap(),
            ("byte-bpe".into(), MatchReason::MatchingRawCounts)
        );
        for (id, shared) in [("alias", false), ("byte-bpe", false), ("alias", true)] {
            assert_eq!(
                attach(&format!("org/New={id}"), shared).unwrap(),
                (id.into(), MatchReason::Explicit)
            );
        }
    }

    #[rstest]
    fn excluded_tokenizers_and_other_algorithms_are_no_match() {
        let copy = workspace();
        let mut inputs = inputs(copy.path());
        // Rename the family, so that its counts belong to another algorithm.
        let text = inputs.families.remove(Path::new("bpe/byte-bpe.toml"));
        let path = family_path(TokenizerFamily::Unigram, "byte-bpe");
        inputs.families.insert(path, text.unwrap());
        add_equal(&mut inputs, "excluded", Some("a reason"));
        let bytes = respaced(&byte_level(&[]));
        let family = r#"evidence = "documented"
[[source]]
kind = "provider"
reference = "https://example.com"
models = ["unlabelled-1"]
"#;
        inputs
            .families
            .insert("bpe/unlabelled.toml".into(), family.into());
        for (arg, expected) in [
            (
                "org/New",
                "no equal tokenizer; rerun with org/New=TOKENIZER_ID",
            ),
            (
                "org/New=excluded",
                "excluded is excluded from fits: a reason",
            ),
            (
                "org/New=byte-bpe",
                "its algorithm is bpe, but byte-bpe is unigram",
            ),
            (
                "org/New=unlabelled",
                "unlabelled has no local labels to compare its counts with",
            ),
        ] {
            let error = pin(&mut inputs, &pins(&[arg]), &|_| Ok(hub_file(&bytes))).unwrap_err();
            assert_eq!(error.to_string(), format!("org/New: {expected}"));
        }
    }

    #[rstest]
    fn new_files_are_compared_with_refreshed_labels() {
        let copy = workspace();
        let root = copy.path();
        let bytes = byte_level(&[]);
        let labels = root.join(labels::file("byte-bpe"));
        fs::remove_file(&labels).unwrap();
        cache(root, &bytes);
        train_with(root, &["org/New"], &respaced(&bytes)).unwrap();
        assert!(labels.is_file());
        assert_eq!(read_lock(root).artifact[0].tokenizer, "byte-bpe");
    }

    #[rstest]
    fn the_same_bytes_of_two_repositories_share_an_artifact() {
        let copy = workspace();
        let root = copy.path();
        let equal = respaced(&byte_level(&[]));
        train_with(root, &["org/B", "org/A"], &equal).unwrap();
        let before = contents(root);
        let lock = read_lock(root);
        assert_eq!(lock.artifact.len(), 1);
        let repos: Vec<_> = lock.artifact[0].checkpoints.keys().collect();
        assert_eq!(repos, ["org/A", "org/B"]);

        // Known pins need no download, and a broken file changes nothing.
        let corpus = dataset::committed().unwrap();
        let known = pins(&["org/A", "org/B=byte-bpe", "org/Bytes"]);
        train(root, corpus, false, &known, &no_hub).unwrap();
        assert_eq!(contents(root), before);
        assert!(train_with(root, &["org/C=new"], b"broken").is_err());
        assert_eq!(contents(root), before);
        let error = pin_with(root, &["org/A=rare"], b"").err().unwrap();
        assert_eq!(error.to_string(), "org/A: already pinned to byte-bpe");
    }

    #[rstest]
    fn a_near_twin_shares_and_a_distant_tokenizer_does_not() {
        let copy = workspace();
        let lock = read_lock(copy.path());
        assert_eq!(lock.fits["rare"], "byte-bpe");
        let common = byte_level(&[("e", "Ġ"), ("t", "h"), ("th", "eĠ")]);
        train_with(copy.path(), &["org/Common=common"], &common).unwrap();
        assert_eq!(read_lock(copy.path()).fits["common"], "common");
    }

    /// A `tekken.json` with a token for each byte, like [`byte_level`] without merges.
    fn tekken() -> Vec<u8> {
        const DIGITS: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let digit = |i: usize| char::from(DIGITS[i]);
        let base64 = |byte: usize| format!("{}{}==", digit(byte >> 2), digit((byte & 3) << 4));
        let vocab: Vec<_> = (0..256)
            .map(|byte| serde_json::json!({"rank": byte, "token_bytes": base64(byte)}))
            .collect();
        let config = serde_json::json!({
            "pattern": "(?s).+",
            "default_vocab_size": 256,
            "default_num_special_tokens": 0,
        });
        serde_json::to_vec(&serde_json::json!({"config": config, "vocab": vocab})).unwrap()
    }

    #[rstest]
    fn a_tekken_file_is_pinned_at_its_own_path() {
        let hub = |_: &str| {
            let file = "tekken.json";
            Ok(HubFile {
                file,
                ..hub_file(&tekken())
            })
        };
        let run = |root: &Path, args: &[&str]| {
            let corpus = dataset::committed().unwrap();
            train(root, corpus, false, &pins(args), &hub).unwrap();
            let catalog = ModelCatalog::read(&root.join(FAMILIES)).unwrap();
            let model = ModelId::new("org/Tekken").unwrap();
            let resolved = catalog.resolve_text(model).unwrap();
            assert_eq!(resolved.tokenizer.id().as_str(), "byte-bpe");
            assert!(resolved.sources.iter().any(|pin| {
                matches!(pin, LabelSource::HuggingFace { repo, file, .. }
                    if repo == "org/Tekken" && file == "tekken.json")
            }));
        };
        run(workspace().path(), &["org/Tekken"]);
        run(copy(&[]).path(), &["org/Tekken=byte-bpe"]);
    }

    #[rstest]
    #[case::empty("org/a=", "is not a tokenizer ID")]
    #[case::uppercase("org/a=New", "is not a tokenizer ID")]
    #[case::path("org/a=../new", "is not a tokenizer ID")]
    #[case::leading_dash("org/a=-new", "is not a tokenizer ID")]
    #[case::hidden("org/a=.new", "is not a tokenizer ID")]
    #[case::cargo_feature("org/a=mistral_nemo", "same Cargo feature as mistral-nemo")]
    #[case::repository("a", "expected OWNER/REPO")]
    #[case::url("https://huggingface.co/org/a", "expected OWNER/REPO")]
    fn invalid_pins_fail_before_any_download(#[case] arg: &str, #[case] expected: &str) {
        let copy = copy(&["mistral-nemo"]);
        let root = copy.path();
        let before = contents(root);
        let corpus = dataset::committed().unwrap();
        let args = pins(&["org/fine=fine", arg]);
        let error = train(root, corpus, false, &args, &no_hub).unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
        assert_eq!(contents(root), before);
    }

    #[rstest]
    #[case::unknown_or_bad_token(
        "api/models/org/a",
        401,
        "org/a: no public repository has this ID, which is case-sensitive, or HF_TOKEN is invalid"
    )]
    #[case::unknown_with_a_token(
        "api/models/org/a",
        404,
        "org/a: no public repository has this ID, which is case-sensitive"
    )]
    #[case::no_file(
        "org/a/resolve/main/tekken.json",
        404,
        "org/a: has no tokenizer.json or tekken.json; for another tokenizer file, write a family file"
    )]
    #[case::outage("api/models/org/a", 503, "org/a: api/models/org/a: http status: 503")]
    fn a_failed_download_names_the_repository(
        #[case] url: &str,
        #[case] status: u16,
        #[case] expected: &str,
    ) {
        let error = stopdividingbyfour_tokenizers::Error::Fetch {
            url: url.into(),
            source: ureq::Error::StatusCode(status),
        };
        let error = refuse("org/a", unavailable(&error)).to_string();
        assert_eq!(error, expected);
    }

    #[rstest]
    fn new_ids_collide_with_each_other() {
        let catalog = ModelCatalog::default();
        let check = |args| check_pins(&catalog, &pins(args));
        assert!(check(&["org/a=x-1", "org/b=x-1", "org/c=x.1"]).is_ok());
        let error = check(&["org/a=x-1", "org/b=x_1"]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "org/b: x_1 would have the same Cargo feature as x-1"
        );
    }

    #[rstest]
    fn new_rules_validate_against_regenerated_probes() {
        let copy = copy(&["llama3"]);
        let root = copy.path();
        let rule = r#"[[source]]
kind = "huggingface"
model_type = "llama"
vocab_size = 128256
tokenizer = "llama3"
"#;
        fs::write(root.join(FAMILIES).join(RULES), rule).unwrap();
        let mut lock = read_lock(root);
        lock.probes = Probes::default();
        write_lock(root, &lock);
        assert!(ModelCatalog::read(&root.join(FAMILIES)).is_err());
        train_with(root, &[], b"").unwrap();
        assert!(ModelCatalog::read(&root.join(FAMILIES)).is_ok());
    }

    #[rstest]
    fn a_documented_alias_is_not_a_tokenizer_pin() {
        let copy = copy(&[]);
        let root = copy.path();
        let family = r#"evidence = "documented"
[[source]]
kind = "provider"
reference = "https://huggingface.co/docs/transformers/model_doc/byt5"
models = ["google/byt5-small"]
"#;
        let mut inputs = inputs(root);
        inputs
            .families
            .insert("bytes/byt5.toml".into(), family.into());
        let error = pin(&mut inputs, &pins(&["google/byt5-small"]), &no_hub).unwrap_err();
        assert_eq!(
            error.to_string(),
            "google/byt5-small: is a model of byt5, but no tokenizer file is pinned for it"
        );
    }

    #[rstest]
    #[case("tokenizer.json")]
    #[case("tokenizer-compat/tokenizer.json")]
    #[case("custom/v2.json")]
    fn inline_pins_and_their_mirrors_share_a_fingerprint(#[case] file: &str) {
        let copy = copy(&[]);
        let mut inputs = inputs(copy.path());
        let bytes = b"existing file";
        let family = format!(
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
        );
        inputs.families.insert("bpe/example.toml".into(), family);
        let args = pins(&["org/original", "org/mirror"]);
        pin(&mut inputs, &args, &|repo| {
            assert_eq!(repo, "org/mirror");
            Ok(hub_file(bytes))
        })
        .unwrap();
        let catalog = inputs.catalog().unwrap();
        let resolve = |repo| catalog.resolve_text(ModelId::new(repo).unwrap()).unwrap();
        for (repo, path) in [("org/original", file), ("org/mirror", "tokenizer.json")] {
            let resolved = resolve(repo);
            assert_eq!(resolved.tokenizer.id().as_str(), "example");
            let defaults = &resolved.tokenizer.default_sources;
            assert_eq!(defaults.len(), 2);
            assert!(defaults.iter().any(|pin| {
                matches!(pin, LabelSource::HuggingFace { repo: pinned, file, .. }
                    if pinned == repo && file == path)
            }));
        }
        pin(&mut inputs, &args, &no_hub).unwrap();
        assert!(pin(&mut inputs, &pins(&["org/original=other"]), &no_hub).is_err());
    }

    /// Adds one more pinned file to `cl100k_base`.
    fn cl100k_with_file(sha256: &str) -> (tempfile::TempDir, Inputs) {
        let copy = copy(&["cl100k_base"]);
        let mut inputs = inputs(copy.path());
        inputs.lock.artifact.clear();
        let family = inputs
            .families
            .get_mut(Path::new("bpe/cl100k_base.toml"))
            .unwrap();
        family.push_str(&format!(
            r#"
[[source]]
kind = "huggingface"
file = "custom/v2.json"
sha256 = "{sha256}"
[source.checkpoints]
"org/inline" = "{}"
"#,
            "a".repeat(40)
        ));
        (copy, inputs)
    }

    #[rstest]
    fn inline_pins_keep_their_full_corpus_evidence() {
        let lock = copy(&["cl100k_base"]);
        let lock = read_lock(lock.path());
        let sha = &lock.artifact[0].sha256;
        let (_copy, mut inputs) = cl100k_with_file(sha);
        // The cache does not exist, so counting the file again would download it.
        verify(&mut inputs, Path::new("unused")).unwrap();
        let catalog = inputs.catalog().unwrap();
        let counted = raw_counts(&inputs, &catalog).unwrap();
        assert_eq!(counted[sha], lock.raw_counts[sha]);
        assert_eq!(counted.len(), 2);
    }

    #[rstest]
    #[case::uncounted(None)]
    #[case::stale(Some("0".repeat(64)))]
    fn a_file_without_current_evidence_must_agree_with_the_labels(
        #[case] evidence: Option<String>,
    ) {
        let bytes = byte_level(&[]);
        let (copy, mut inputs) = cl100k_with_file(&sha256_hex(&bytes));
        let sha = cache(copy.path(), &bytes);
        let digests = &mut inputs.lock.raw_counts;
        digests.extend(evidence.map(|digest| (sha.clone(), digest)));

        let catalog = inputs.catalog().unwrap();
        let error = raw_counts(&inputs, &catalog).unwrap_err().to_string();
        let expected = format!("cl100k_base: no count evidence that the pinned file {sha}");
        assert!(error.contains(&expected), "{error}");
        let error = verify(&mut inputs, &copy.path().join(CACHE))
            .unwrap_err()
            .to_string();
        let expected = format!(
            "cl100k_base: the pinned file {sha} (https://huggingface.co/org/inline/resolve/{}/\
             custom/v2.json) disagrees with the labels",
            "a".repeat(40)
        );
        assert!(error.contains(&expected), "{error}");
    }

    #[rstest]
    fn train_verifies_files_without_evidence() {
        let copy = workspace();
        let root = copy.path();
        let agreeing = respaced(&byte_level(&[]));
        train_with(root, &["org/New"], &agreeing).unwrap();
        let mut lock = read_lock(root);
        let digest = lock.raw_counts.remove(&cache(root, &agreeing)).unwrap();
        write_lock(root, &lock);
        train_with(root, &[], b"").unwrap();
        let sha = &lock.artifact[0].sha256;
        assert_eq!(read_lock(root).raw_counts[sha], digest);

        lock.artifact[0].sha256 = cache(root, &respaced(&rare_merge()));
        write_lock(root, &lock);
        let before = contents(root);
        let error = train_with(root, &[], b"").unwrap_err();
        assert!(
            matches!(&error, Error::Several(errors)
                if matches!(&errors[..], [Error::OtherCounts { id, .. }] if id == "byte-bpe")),
            "{error}"
        );
        assert_eq!(contents(root), before);
    }
}
