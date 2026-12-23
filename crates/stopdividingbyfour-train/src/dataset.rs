//! stopdividingbyfour's frozen corpus: the JSONL files in data/corpus plus the original fixtures in
//! data/fixtures.jsonl. Text only: labels come from each tokenizer.

use std::{ffi::OsString, path::Path};

use serde::Deserialize;
pub use stopdividingbyfour_dataset::{sha256_hex, Dataset as Corpus, Row};
use stopdividingbyfour_dataset::{
    source::{self, LocalDir},
    tag_hash, Layout, Source,
};

use crate::error::{Error, Result};

/// Every corpus group has documents in each of these. The other splits hold only fixtures.
const GROUP_SPLITS: [&str; 4] = ["train", "validation", "calibration", "test"];

const LAYOUT: Layout = Layout {
    splits: &[
        "train",
        "validation",
        "calibration",
        "test",
        "legacy_short",
        "legacy_long",
    ],
};

const FIXTURES: &str = include_str!("../data/fixtures.jsonl");

#[derive(Deserialize)]
struct Fixture {
    split: String,
    tag: String,
    text: String,
}

/// The digest that label files record next to the corpus digest.
pub fn fixtures_sha256() -> String {
    sha256_hex(FIXTURES.as_bytes())
}

/// The committed corpus, whatever the environment says.
#[cfg(test)]
pub fn committed() -> Result<Corpus> {
    let default = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/corpus");
    load(source(None, &default)?.as_ref(), None)
}

/// `location` is a local directory or `s3://bucket/prefix`; without one, the corpus is `default`.
pub fn source(location: Option<OsString>, default: &Path) -> Result<Box<dyn Source>> {
    if let Some(location) = location {
        return Ok(source::parse(&location)?);
    }
    if !default.is_dir() {
        return Err(Error::MissingCorpus(default.to_owned()));
    }
    Ok(Box::new(LocalDir::new(default)))
}

pub fn load(source: &dyn Source, expected_digest: Option<&str>) -> Result<Corpus> {
    let mut corpus = Corpus::read(source, LAYOUT, expected_digest)?;
    corpus.require_group_splits(&GROUP_SPLITS)?;
    for line in FIXTURES.lines() {
        let Fixture { split, tag, text } = serde_json::from_str(line)?;
        let row = Row {
            text,
            doc: tag_hash(&tag),
            domain: format!("fixture-{tag}"),
        };
        corpus.extend(&split, [row]);
    }
    corpus.require_nonempty()?;
    let counts: Vec<_> = corpus
        .splits()
        .map(|(name, rows)| format!("{name} {}", rows.len()))
        .collect();
    eprintln!("rows: {}", counts.join(", "));
    Ok(corpus)
}

#[cfg(test)]
mod tests {
    use rstest::{fixture, rstest};

    use super::*;

    /// One file per document, numbered so that repeated splits are distinct files.
    fn snapshot(dir: &Path, splits: &[&str]) {
        for (i, split) in splits.iter().enumerate() {
            let line = format!(
                r#"{{"source":"doc-{split}","split":"{split}","domain":"example","samples":[["excerpt","text for {split}"]]}}"#
            );
            std::fs::write(dir.join(format!("{i}.jsonl")), line + "\n").unwrap();
        }
    }

    #[fixture]
    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[rstest]
    fn reads_local_sources_and_checks_the_snapshot_pin(
        temp_dir: tempfile::TempDir,
        #[values(false, true)] explicit_location: bool,
    ) {
        snapshot(
            temp_dir.path(),
            &["train", "validation", "calibration", "test"],
        );
        let pin = load(source(None, temp_dir.path()).unwrap().as_ref(), None)
            .unwrap()
            .sha256;
        let location = explicit_location.then(|| temp_dir.path().into());
        let source = source(location, temp_dir.path()).unwrap();
        let corpus = load(source.as_ref(), Some(&pin)).unwrap();
        assert_eq!(corpus.sha256, pin);
        assert_eq!(corpus.split("test")[0].text, "text for test");
        assert!(corpus.split("train").len() > 1);
        assert!(load(source.as_ref(), Some(&"0".repeat(64)))
            .err()
            .unwrap()
            .to_string()
            .contains("SHA-256 mismatch"));
    }

    #[rstest]
    fn missing_corpus_returns_error() {
        assert!(matches!(
            source(None, Path::new("missing")),
            Err(Error::MissingCorpus(_))
        ));
    }

    #[rstest]
    #[case::incomplete(&["train"], "has no samples")]
    #[case::duplicate(&["train", "train"], "duplicate document")]
    fn incomplete_or_duplicate_documents_return_a_training_error(
        temp_dir: tempfile::TempDir,
        #[case] splits: &[&str],
        #[case] expected: &str,
    ) {
        snapshot(temp_dir.path(), splits);
        let source = source(None, temp_dir.path()).unwrap();
        assert!(load(source.as_ref(), None)
            .err()
            .unwrap()
            .to_string()
            .contains(expected));
    }
}
