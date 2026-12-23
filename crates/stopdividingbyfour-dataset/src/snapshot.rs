//! Parses a directory of JSONL files into one dataset with a layout-independent order and digest.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{
    dataset::key, error::Location, sha256_hex, Dataset, Error, Layout, Result, Row, Source,
};

#[derive(Deserialize)]
struct Document {
    source: String,
    domain: String,
    split: String,
    samples: Vec<(String, String)>,
}

struct Line {
    /// SHA-256 of the document's source: its position in the dataset.
    order: String,
    at: Location,
    raw: String,
    doc: Document,
}

impl Dataset {
    /// Reads every `*.jsonl` file of a snapshot and, when `expected_sha256` is given, checks it
    /// against the snapshot's digest. Documents are ordered by the SHA-256 of their source, and
    /// the digest covers their lines in that order, so neither depends on how documents are
    /// divided into files. Splits may be empty; see [`Dataset::require_nonempty`].
    pub fn read(
        source: &dyn Source,
        layout: Layout,
        expected_sha256: Option<&str>,
    ) -> Result<Self> {
        if expected_sha256
            .is_some_and(|pin| pin.len() != 64 || !pin.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(Error::InvalidPin);
        }
        let fetched = source.fetch()?;
        let dir = fetched.path();
        let open = |source| Error::Open {
            path: dir.to_owned(),
            source,
        };
        let mut files = Vec::new();
        for entry in fs::read_dir(dir).map_err(open)? {
            let path = entry.map_err(open)?.path();
            if path.is_file() && path.extension().is_some_and(|e| e == "jsonl") {
                files.push(path);
            }
        }
        if files.is_empty() {
            return Err(Error::NoFiles(dir.to_owned()));
        }
        files.sort();

        let mut lines = Vec::new();
        for path in files {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let file = File::open(&path).map_err(|source| Error::Open { path, source })?;
            for (index, raw) in BufReader::new(file).lines().enumerate() {
                let at = Location {
                    file: name.clone(),
                    line: index + 1,
                };
                let raw = match raw {
                    Ok(raw) => raw,
                    Err(source) => return Err(Error::ReadLine { at, source }),
                };
                if raw.trim().is_empty() {
                    continue;
                }
                let doc: Document = match serde_json::from_str(&raw) {
                    Ok(doc) => doc,
                    Err(source) => return Err(Error::Json { at, source }),
                };
                let order = sha256_hex(doc.source.as_bytes());
                lines.push(Line {
                    order,
                    at,
                    raw,
                    doc,
                });
            }
        }
        lines.sort_by(|a, b| a.order.cmp(&b.order));

        let mut digest = Sha256::new();
        let mut sets: BTreeMap<&'static str, Vec<Row>> =
            layout.splits.iter().map(|s| (*s, Vec::new())).collect();
        let mut docs: BTreeMap<(String, String), usize> = BTreeMap::new();
        let mut seen = HashSet::new();
        let mut sources = HashSet::new();
        for Line { at, raw, doc, .. } in lines {
            digest.update(raw.as_bytes());
            digest.update(b"\n");
            if !sources.insert(doc.source) {
                return Err(Error::DuplicateSource { at });
            }
            let Some(rows) = sets.get_mut(doc.split.as_str()) else {
                return Err(Error::UnknownSplit {
                    at,
                    split: doc.split,
                });
            };
            let count = docs.entry((doc.split, doc.domain.clone())).or_default();
            let index = *count;
            *count += 1;
            for (_, text) in doc.samples {
                if !seen.insert(key(&text)) {
                    return Err(Error::DuplicateSample { at });
                }
                rows.push(Row {
                    text,
                    domain: doc.domain.clone(),
                    doc: index,
                });
            }
        }
        let sha256 = format!("{:x}", digest.finalize());
        if let Some(expected) = expected_sha256 {
            if !expected.eq_ignore_ascii_case(&sha256) {
                return Err(Error::Digest {
                    expected: expected.to_owned(),
                    actual: sha256,
                });
            }
        }
        Ok(Self {
            layout,
            sets,
            seen,
            sha256,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use rstest::{fixture, rstest};

    use super::*;
    use crate::source;

    const LAYOUT: Layout = Layout {
        splits: &["train", "test"],
    };

    fn line((source, split, text): &(&str, &str, &str)) -> String {
        format!(
            r#"{{"source":"{source}","split":"{split}","domain":"d","samples":[["s","{text}"]]}}"#
        )
    }

    type Docs<'a> = &'a [(&'a str, &'a str, &'a str)];

    /// Replaces the snapshot with the given files.
    fn write(dir: &Path, files: &[(&str, Docs)]) {
        for entry in fs::read_dir(dir).unwrap() {
            fs::remove_file(entry.unwrap().path()).unwrap();
        }
        for (name, lines) in files {
            let text: String = lines.iter().map(|l| line(l) + "\n").collect();
            fs::write(dir.join(name), text).unwrap();
        }
    }

    fn read(dir: &Path, pin: Option<&str>) -> Result<Dataset> {
        let source = source::parse(dir.as_os_str()).unwrap();
        Dataset::read(source.as_ref(), LAYOUT, pin)
    }

    #[fixture]
    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[rstest]
    fn numbers_documents_and_checks_the_pin(temp_dir: tempfile::TempDir) {
        let docs = [
            ("a", "train", "one"),
            ("b", "train", "two"),
            ("c", "train", "three"),
            ("d", "test", "four"),
        ];
        write(temp_dir.path(), &[("one.jsonl", &docs)]);
        let mut data = read(temp_dir.path(), None).unwrap();
        let pin = data.sha256.clone();
        let docs_of = |split| -> Vec<_> { data.split(split).iter().map(|r| r.doc).collect() };
        assert_eq!(docs_of("train"), [0, 1, 2]);
        assert_eq!(docs_of("test"), [0]);
        assert_eq!(data.split("test")[0].text, "four");
        data.require_nonempty().unwrap();
        let row = |text: &str| Row {
            text: text.into(),
            domain: "x".into(),
            doc: 0,
        };
        assert_eq!(data.extend("test", [row("ONE "), row("five")]), 1);
        assert!(matches!(
            read(temp_dir.path(), Some(&"0".repeat(64))),
            Err(Error::Digest { .. })
        ));
        assert!(matches!(
            read(temp_dir.path(), Some("abc")),
            Err(Error::InvalidPin)
        ));

        // Order and digest follow the documents, not the files that hold them.
        let texts = |data: &Dataset| -> Vec<String> {
            let rows = data.split("train").iter();
            rows.map(|r| r.text.clone()).collect()
        };
        let expected = texts(&data);
        write(
            temp_dir.path(),
            &[
                ("x.jsonl", &[docs[3], docs[2]]),
                ("y.jsonl", &[docs[1], docs[0]]),
                ("ignored.txt", &[("e", "other", "five")]),
            ],
        );
        let moved = read(temp_dir.path(), Some(&pin)).unwrap();
        assert_eq!(texts(&moved), expected);
    }

    #[rstest]
    fn samples_share_the_number_of_their_document(temp_dir: tempfile::TempDir) {
        let doc = |source: &str, domain: &str| {
            format!(
                r#"{{"source":"{source}","split":"train","domain":"{domain}","samples":[["s","{source} 1"],["s","{source} 2"]]}}"#
            ) + "\n"
        };
        let text = doc("a", "ko") + &doc("b", "ko") + &doc("c", "en");
        fs::write(temp_dir.path().join("a.jsonl"), text).unwrap();
        let data = read(temp_dir.path(), None).unwrap();
        let docs_of = |group| -> Vec<_> { data.group(group, "train").map(|r| r.doc).collect() };
        assert_eq!(docs_of("ko"), [0, 0, 1, 1]);
        assert_eq!(docs_of("en"), [0, 0]);
    }

    #[rstest]
    fn rejects_empty_dir_and_empty_split(temp_dir: tempfile::TempDir) {
        assert!(matches!(
            read(temp_dir.path(), None),
            Err(Error::NoFiles(_))
        ));
        write(temp_dir.path(), &[("a.jsonl", &[("a", "train", "x")])]);
        let data = read(temp_dir.path(), None).unwrap();
        assert!(matches!(
            data.require_nonempty(),
            Err(Error::EmptySplit("test"))
        ));
    }

    #[rstest]
    fn looks_up_groups_and_requires_their_splits(temp_dir: tempfile::TempDir) {
        let doc = |source: &str, split: &str, domain: &str| {
            format!(
                r#"{{"source":"{source}","split":"{split}","domain":"{domain}","samples":[["s","{source}"]]}}"#
            ) + "\n"
        };
        let path = temp_dir.path().join("a.jsonl");
        let mut text = doc("a", "train", "ko") + &doc("b", "test", "ko") + &doc("c", "train", "en");
        fs::write(&path, &text).unwrap();
        let data = read(temp_dir.path(), None).unwrap();
        assert_eq!(data.groups().into_iter().collect::<Vec<_>>(), ["en", "ko"]);
        let test: Vec<_> = data.group("ko", "test").map(|r| r.text.as_str()).collect();
        assert_eq!(test, ["b"]);
        data.require_nonempty().unwrap();
        assert!(matches!(
            data.require_group_splits(&["train", "test"]),
            Err(Error::EmptyGroupSplit { group, split: "test" }) if group == "en"
        ));

        text += &doc("d", "test", "en");
        fs::write(&path, &text).unwrap();
        let data = read(temp_dir.path(), None).unwrap();
        data.require_group_splits(&["train", "test"]).unwrap();
    }

    #[rstest]
    #[case::duplicate_document(
        &[("a", "train", "x")],
        &[("a", "test", "y")],
        "duplicate document"
    )]
    #[case::duplicate_sample(
        &[("a", "train", "x")],
        &[("b", "test", " X")],
        "duplicate sample"
    )]
    #[case::unknown_split(&[("a", "other", "x")], &[], "at a.jsonl:1")]
    fn rejects_bad_documents(
        temp_dir: tempfile::TempDir,
        #[case] a: Docs,
        #[case] b: Docs,
        #[case] expected: &str,
    ) {
        write(temp_dir.path(), &[("a.jsonl", a), ("b.jsonl", b)]);
        let error = read(temp_dir.path(), None).err().unwrap();
        assert!(error.to_string().contains(expected), "{error}");
    }
}
