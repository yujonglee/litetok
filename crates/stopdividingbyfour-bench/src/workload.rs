use std::{borrow::Cow, path::Path};
use std::{
    fs::File,
    io::{BufRead, BufReader},
};

use crate::fixtures::{clip, synthetic};
use crate::{Error, Result};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Case {
    Varied,
    Replay,
    Repeat,
    SharedPrefix,
}

impl Case {
    pub fn name(self) -> &'static str {
        match self {
            Self::Varied => "varied",
            Self::Replay => "replay",
            Self::Repeat => "repeat",
            Self::SharedPrefix => "shared-prefix",
        }
    }

    pub fn select(name: &str) -> Result<Vec<Self>> {
        let cases = [Self::Varied, Self::Replay, Self::Repeat, Self::SharedPrefix];
        if name == "all" {
            return Ok(cases.to_vec());
        }
        Ok(vec![cases
            .into_iter()
            .find(|c| c.name() == name)
            .ok_or_else(|| Error::UnknownCase(name.to_owned()))?])
    }
}

pub(crate) fn documents(input: Option<&Path>, count: usize, limit: usize) -> Result<Vec<String>> {
    if let Some(path) = input {
        let mut docs = Vec::new();
        let json_strings = path.extension().is_some_and(|ext| ext == "jsonl");
        for line in BufReader::new(File::open(path)?).lines() {
            let line = line?;
            if line.is_empty() {
                continue;
            }
            let prompt: String = if json_strings {
                serde_json::from_str(&line)?
            } else {
                line
            };
            let text = clip(&prompt, limit);
            if !text.is_empty() {
                docs.push(text.to_owned());
            }
            if docs.len() == count {
                break;
            }
        }
        if docs.len() < count {
            return Err(Error::ShortInput {
                path: path.to_owned(),
                needed: count,
                found: docs.len(),
            });
        }
        Ok(docs)
    } else {
        Ok((0..count).map(|id| synthetic(id, limit)).collect())
    }
}

pub(crate) struct Workload<'a> {
    pub docs: Cow<'a, [String]>,
    pub warmup: Vec<&'a str>,
}

impl<'a> Workload<'a> {
    pub fn new(case: Case, source: &'a [String], limit: usize) -> Self {
        match case {
            Case::Repeat => Self {
                docs: Cow::Borrowed(&source[..1]),
                warmup: vec![&source[0]],
            },
            Case::Varied => Self {
                docs: Cow::Borrowed(source),
                warmup: vec![],
            },
            Case::Replay => Self {
                docs: Cow::Borrowed(source),
                warmup: source.iter().map(String::as_str).collect(),
            },
            Case::SharedPrefix => {
                let prefix = clip(&source[0], limit - limit / 4);
                let docs = source[1..]
                    .iter()
                    .map(|text| format!("{prefix}{}", clip(text, limit - prefix.len())))
                    .collect();
                Self {
                    docs: Cow::Owned(docs),
                    warmup: vec![prefix],
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::{fixture, rstest};

    use super::*;

    #[fixture]
    fn sample_documents() -> Vec<String> {
        documents(None, 9, 512).unwrap()
    }

    #[rstest]
    fn prefix_is_warmed_and_suffixes_vary_within_byte_budget(sample_documents: Vec<String>) {
        let workload = Workload::new(Case::SharedPrefix, &sample_documents, 512);
        let prefix = workload.warmup[0];
        assert_eq!(workload.docs.len(), 8);
        assert!(workload
            .docs
            .iter()
            .all(|s| s.starts_with(prefix) && s.len() <= 512));
        assert_ne!(workload.docs[0], workload.docs[1]);
        assert_eq!(clip("a한b", 3), "a");
    }
}
