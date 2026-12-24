//! The label store: exact raw-text token counts of the corpus, one file per tokenizer in
//! data/labels. Raw-text weights are fitted from the corpus and these files, without the tokenizer.
//!
//! Every count means the same thing for every tokenizer: the number of tokens for raw text,
//! with no BOS/EOS, no chat template, and special-token strings such as `<|endoftext|>` counted
//! as plain text. They come from a pinned tokenizer file or from a hosted tokenizer.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use stopdividingbyfour_registry::{LabelSource, Source};

use crate::{
    counts::{self, raw_counts, RawCounter},
    dataset::{fixtures_sha256, sha256_hex, Corpus, Row},
    error::{all, Error, Result},
    workspace::Inputs,
};

/// The label store, relative to the repository root.
pub const DIRECTORY: &str = "crates/stopdividingbyfour-train/data/labels";

/// The label file of a tokenizer, relative to the repository root.
pub fn file(id: &str) -> PathBuf {
    Path::new(DIRECTORY).join(format!("{id}.json"))
}

/// Token counts by split, in the corpus's row order.
pub type Counts = BTreeMap<String, Vec<usize>>;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Labels {
    #[serde(rename = "tokenizer_id")]
    pub id: String,
    pub source: LabelSource,
    corpus_sha256: String,
    fixtures_sha256: String,
    pub counts: Counts,
}

/// Every label file in `dir` by tokenizer, whichever corpus it was measured on.
pub fn read(dir: &Path) -> Result<BTreeMap<String, Labels>> {
    let mut all = BTreeMap::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            let labels = Labels::read(&path)?;
            all.insert(labels.id.clone(), labels);
        }
    }
    Ok(all)
}

fn hosted(source: &LabelSource) -> bool {
    matches!(source, LabelSource::RawTextCounts { .. })
}

/// The error for labels that are missing or do not count what the repository declares.
fn not_current_error(id: &str, source: &LabelSource) -> Error {
    if hosted(source) {
        Error::UncollectedLabels(id.to_owned())
    } else {
        Error::StaleLabels(id.to_owned())
    }
}

/// The labels of `id`, if they count this corpus with the source that its family file declares.
pub fn current<'a>(
    labels: &'a BTreeMap<String, Labels>,
    id: &str,
    source: &LabelSource,
    corpus: &Corpus,
) -> Result<&'a Labels> {
    let labels = labels.get(id).filter(|labels| labels.source == *source);
    let labels = labels.ok_or_else(|| not_current_error(id, source))?;
    labels.check(corpus)?;
    Ok(labels)
}

/// Counts the corpus again with each local tokenizer whose labels are not current. Hosted labels
/// must be current already, which is checked before anything is counted.
pub fn refresh(inputs: &mut Inputs, cache: &Path) -> Result<()> {
    let catalog = inputs.catalog()?;
    let corpus = &inputs.corpus;
    let (hosted, local): (Vec<_>, Vec<_>) = inputs
        .declared(&catalog)
        .partition(|(_, source)| hosted(source));
    let check = |id: &str, source| current(&inputs.labels, id, source, corpus);
    all(hosted
        .iter()
        .map(|(entry, source)| check(entry.id().as_str(), source)))?;
    let outdated: Vec<_> = local
        .into_iter()
        .filter(|(entry, source)| check(entry.id().as_str(), source).is_err())
        .collect();
    let measured: Vec<_> = outdated
        .par_iter()
        .map(|(entry, source)| {
            let id = entry.id().as_str();
            let counter = counts::label_counter(entry, source, cache)?;
            let labels = Labels::measure(id, source, counter.as_ref(), corpus)?;
            eprintln!("counted {id}");
            Ok(labels)
        })
        .collect();
    for labels in all(measured)? {
        inputs.labels.insert(labels.id.clone(), labels);
    }
    Ok(())
}

impl Labels {
    /// Reads a label file, which is named after its tokenizer.
    pub fn read(path: &Path) -> Result<Self> {
        let bytes = fs::read(path).map_err(|source| Error::CountFile {
            path: path.to_owned(),
            source,
        })?;
        let labels: Self = serde_json::from_slice(&bytes).map_err(|source| Error::LabelJson {
            path: path.to_owned(),
            source,
        })?;
        if path.file_stem().is_none_or(|stem| stem != &*labels.id) {
            return Err(labels.invalid("the file has another tokenizer's name"));
        }
        Ok(labels)
    }

    /// Counts the corpus with a local tokenizer.
    pub fn measure(
        id: &str,
        source: &LabelSource,
        counter: &dyn RawCounter,
        corpus: &Corpus,
    ) -> Result<Self> {
        let labels = Self {
            id: id.to_owned(),
            source: source.clone(),
            corpus_sha256: corpus.sha256.clone(),
            fixtures_sha256: fixtures_sha256(),
            counts: raw_counts(corpus, counter)?,
        };
        if counter.count("")? != 0 {
            return Err(labels.invalid("empty text has tokens, so special tokens are counted"));
        }
        labels.check(corpus)?;
        Ok(labels)
    }

    /// Whether a provider supplied the counts.
    pub fn hosted(&self) -> bool {
        hosted(&self.source)
    }

    /// The registry's pin of a fit trained on these labels. For hosted counts, it is the label file.
    pub fn pin(&self) -> Result<Source> {
        let pin = self.source.pin(&self.sha256()?);
        pin.map_err(|reason| self.invalid(reason))
    }

    /// Fails unless the counts were measured on `corpus` and are possible for its texts.
    pub fn check(&self, corpus: &Corpus) -> Result<()> {
        if self.corpus_sha256 != corpus.sha256 || self.fixtures_sha256 != fixtures_sha256() {
            return Err(not_current_error(&self.id, &self.source));
        }
        if self.counts.len() != corpus.splits().count()
            || corpus.splits().any(|(split, rows)| {
                self.counts
                    .get(split)
                    .is_none_or(|counts| counts.len() != rows.len())
            })
        {
            return Err(self.invalid("the counts do not match the corpus rows"));
        }
        let possible = |(row, count): (&Row, usize)| {
            let bytes = row.raw().len();
            if self.hosted() {
                count <= bytes && (count > 0 || bytes == 0)
            } else {
                // A SentencePiece prefix can add one token. Normalization can remove them all.
                count <= bytes + 1
            }
        };
        if !corpus
            .splits()
            .all(|(split, _)| self.rows(corpus, split).all(possible))
        {
            return Err(self.invalid("a count is impossible for its text"));
        }
        Ok(())
    }

    /// Panics if `name` is not a split of the checked corpus.
    pub fn split(&self, name: &str) -> &[usize] {
        &self.counts[name]
    }

    /// One split's rows with their counts.
    pub fn rows<'s, 'a: 's>(
        &'s self,
        corpus: &'a Corpus,
        split: &str,
    ) -> impl Iterator<Item = (&'a Row, usize)> + 's {
        corpus
            .split(split)
            .iter()
            .zip(self.split(split).iter().copied())
    }

    /// Equal digests mean equal counts of the same texts, whichever tokenizers were counted.
    pub fn digest(&self) -> Result<String> {
        Ok(sha256_hex(&serde_json::to_vec(&(
            "raw-v2",
            &self.corpus_sha256,
            &self.fixtures_sha256,
            &self.counts,
        ))?))
    }

    /// The label file's SHA-256. It pins hosted counts.
    pub fn sha256(&self) -> Result<String> {
        Ok(sha256_hex(&self.render()?))
    }

    /// The label file's contents.
    pub fn render(&self) -> Result<Vec<u8>> {
        let mut bytes = serde_json::to_vec(self)?;
        bytes.push(b'\n');
        Ok(bytes)
    }

    fn invalid(&self, reason: &'static str) -> Error {
        Error::InvalidLabels {
            id: self.id.clone(),
            reason,
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::{fixture, rstest};

    use super::*;
    use crate::{dataset, workspace};

    #[fixture]
    #[once]
    fn corpus() -> Corpus {
        dataset::committed().unwrap()
    }

    fn stored(id: &str) -> Labels {
        Labels::read(&workspace::root().join(file(id))).unwrap()
    }

    struct Counter(fn(&str) -> usize);

    impl RawCounter for Counter {
        fn count(&self, text: &str) -> Result<usize> {
            Ok(self.0(text))
        }
    }

    fn measure(corpus: &Corpus, count: fn(&str) -> usize) -> Result<Labels> {
        let source = LabelSource::Tiktoken {
            encoding: "example".into(),
        };
        Labels::measure("example", &source, &Counter(count), corpus)
    }

    #[rstest]
    fn measured_counts_follow_the_corpus_rows(corpus: &Corpus) {
        let labels = measure(corpus, str::len).unwrap();
        for (split, rows) in corpus.splits() {
            let expected: Vec<_> = rows.iter().map(|row| row.text.len()).collect();
            assert_eq!(labels.split(split), expected);
        }
    }

    #[rstest]
    #[case::one_added_token(|text: &str| text.len() + 1, "empty text has tokens")]
    #[case::too_many(|text: &str| text.len() + 2 * usize::from(!text.is_empty()), "impossible")]
    fn measuring_rejects_special_tokens_and_impossible_counts(
        corpus: &Corpus,
        #[case] count: fn(&str) -> usize,
        #[case] expected: &str,
    ) {
        let error = measure(corpus, count).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }

    #[rstest]
    #[case::zero(|l: &mut Labels| l.counts.get_mut("test").unwrap()[0] = 0, "impossible")]
    #[case::more_than_bytes(|l: &mut Labels| l.counts.get_mut("test").unwrap()[0] = 1 << 20, "impossible")]
    #[case::missing_row(|l: &mut Labels| { l.counts.get_mut("test").unwrap().pop(); }, "corpus rows")]
    #[case::missing_split(|l: &mut Labels| { l.counts.remove("test"); }, "corpus rows")]
    #[case::extra_split(|l: &mut Labels| { l.counts.insert("other".into(), vec![]); }, "corpus rows")]
    fn hosted_counts_must_fit_the_corpus(
        corpus: &Corpus,
        #[case] edit: fn(&mut Labels),
        #[case] expected: &str,
    ) {
        let mut labels = stored("grok-4.7");
        labels.check(corpus).unwrap();
        edit(&mut labels);
        let error = labels.check(corpus).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }

    #[rstest]
    #[case::hub_file("llama3")]
    #[case::sentencepiece_file("mistral-sp-v1")]
    #[case::provider_json("cohere-command-a")]
    #[case::rank_file("o200k_base")]
    fn labels_must_count_the_declared_source(corpus: &Corpus, #[case] id: &str) {
        let labels = BTreeMap::from([(id.to_owned(), stored(id))]);
        let declared = labels[id].source.clone();
        assert!(current(&labels, id, &declared, corpus).is_ok());
        let mut other = declared.clone();
        match &mut other {
            LabelSource::HuggingFace { sha256, .. }
            | LabelSource::SentencePiece { sha256, .. }
            | LabelSource::TokenizerJson { sha256, .. } => *sha256 = "0".repeat(64),
            LabelSource::Tiktoken { encoding } => *encoding = "cl100k_base".into(),
            _ => unreachable!(),
        }
        for error in [
            current(&labels, id, &other, corpus),
            current(&BTreeMap::new(), id, &declared, corpus),
        ] {
            assert!(matches!(error, Err(Error::StaleLabels(_))));
        }
    }

    #[rstest]
    fn hosted_labels_must_count_the_declared_model(corpus: &Corpus) {
        let id = "grok-4.7";
        let labels = BTreeMap::from([(id.to_owned(), stored(id))]);
        let model = |model: &str| LabelSource::RawTextCounts {
            model: model.into(),
        };
        assert!(current(&labels, id, &model(id), corpus).is_ok());
        let error = current(&labels, id, &model("grok-4.20"), corpus).unwrap_err();
        assert!(matches!(error, Error::UncollectedLabels(_)));
        assert!(error.to_string().contains("collect_hosted.py grok-4.7"));
    }

    #[rstest]
    #[case::corpus(|labels: &mut Labels| labels.corpus_sha256 = "0".repeat(64))]
    #[case::fixtures(|labels: &mut Labels| labels.fixtures_sha256 = "0".repeat(64))]
    fn counts_of_other_texts_are_stale(corpus: &Corpus, #[case] edit: fn(&mut Labels)) {
        let check = |id| {
            let mut labels = stored(id);
            labels.check(corpus).unwrap();
            edit(&mut labels);
            labels.check(corpus)
        };
        assert!(matches!(check("llama3"), Err(Error::StaleLabels(_))));
        assert!(matches!(
            check("grok-4.7"),
            Err(Error::UncollectedLabels(_))
        ));
    }

    #[rstest]
    fn committed_files_are_named_after_their_tokenizer_and_render_unchanged(corpus: &Corpus) {
        for labels in read(&workspace::root().join(DIRECTORY)).unwrap().values() {
            labels.check(corpus).unwrap();
            let bytes = fs::read(workspace::root().join(file(&labels.id))).unwrap();
            assert_eq!(labels.render().unwrap(), bytes, "{}", labels.id);
        }
    }

    #[rstest]
    #[case::another_name(|bytes: Vec<u8>| bytes, "llama3: invalid raw-text labels")]
    #[case::truncated(|bytes: Vec<u8>| bytes[..1000].to_vec(), "other.json: EOF while parsing")]
    fn a_bad_label_file_is_named(#[case] edit: fn(Vec<u8>) -> Vec<u8>, #[case] expected: &str) {
        let dir = tempfile::tempdir().unwrap();
        let bytes = stored("llama3").render().unwrap();
        fs::write(dir.path().join("other.json"), edit(bytes)).unwrap();
        let error = read(dir.path()).err().unwrap().to_string();
        assert!(error.contains(expected), "{error}");
    }
}
