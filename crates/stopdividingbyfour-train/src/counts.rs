//! Loads pinned tokenizer files and counts the corpus with them.

use std::{
    path::Path,
    sync::{Mutex, PoisonError},
};

use sentencepiece::SentencePieceProcessor;
use stopdividingbyfour_registry::{
    sources::{tekken_json, TokenizerFile},
    CatalogEntry, LabelSource, TokenizerFamily,
};
use stopdividingbyfour_tokenizers::{count_raw, fetch_from_mirrors, hf::family, tiktoken};

use crate::{
    dataset::Corpus,
    error::{Error, Result},
    labels::Counts,
};

/// Counts tokens in raw text with no BOS/EOS, chat template, padding, or truncation,
/// treating special-token strings as plain text.
pub trait RawCounter {
    fn count(&self, text: &str) -> Result<usize>;
}

struct Tiktoken(&'static tiktoken_rs::CoreBPE);

impl RawCounter for Tiktoken {
    fn count(&self, text: &str) -> Result<usize> {
        Ok(self.0.encode_ordinary(text).len())
    }
}

struct HuggingFace(tokenizers::Tokenizer);

impl RawCounter for HuggingFace {
    fn count(&self, text: &str) -> Result<usize> {
        count_raw(&self.0, text).map_err(Error::Tokenizer)
    }
}

impl RawCounter for SentencePieceProcessor {
    fn count(&self, text: &str) -> Result<usize> {
        Ok(self.encode(text)?.len())
    }
}

impl RawCounter for stopdividingbyfour_tokenizers::Tekken {
    fn count(&self, text: &str) -> Result<usize> {
        Ok(self.count_ordinary(text))
    }
}

fn hugging_face(name: &str, bytes: &[u8]) -> Result<(TokenizerFamily, HuggingFace)> {
    let tokenizer =
        tokenizers::from_bytes(bytes).map_err(|source| Error::InvalidTokenizerFile {
            name: name.into(),
            source,
        })?;
    Ok((family(&tokenizer), HuggingFace(tokenizer)))
}

/// Parses a file that the Hub adapter fetched, and detects its algorithm.
pub fn hub_counter(
    repo: &str,
    file: &str,
    bytes: &[u8],
) -> Result<(TokenizerFamily, Box<dyn RawCounter>)> {
    if tekken_json(file) {
        let tekken = stopdividingbyfour_tokenizers::tekken(bytes)?;
        return Ok((TokenizerFamily::Bpe, Box::new(tekken)));
    }
    let (family, counter) = hugging_face(repo, bytes)?;
    Ok((family, Box::new(counter)))
}

/// The counter of a tokenizer's own label source.
pub fn label_counter(
    entry: &CatalogEntry,
    source: &LabelSource,
    cache: &Path,
) -> Result<Box<dyn RawCounter>> {
    if let LabelSource::Tiktoken { encoding } = source {
        let bpe = tiktoken(encoding).ok_or_else(|| Error::UnsupportedEncoding(encoding.clone()))?;
        return Ok(Box::new(Tiktoken(bpe)));
    }
    file_counter(entry, std::slice::from_ref(source), cache)
}

/// Files are downloaded one at a time, because parallel downloads can time out on a slow connection.
static DOWNLOAD: Mutex<()> = Mutex::new(());

/// The counter of one pinned file. `pins` are its mirrors, which the catalog groups by digest.
pub fn file_counter(
    entry: &CatalogEntry,
    pins: &[LabelSource],
    cache: &Path,
) -> Result<Box<dyn RawCounter>> {
    let file = pins
        .first()
        .and_then(|pin| entry.tokenizer_file(pin))
        .ok_or_else(|| Error::NoTokenizerFile(entry.id().to_string()))?;
    let urls: Vec<_> = pins.iter().filter_map(LabelSource::url).collect();
    let fetch = |sha: &str| {
        let _download = DOWNLOAD.lock().unwrap_or_else(PoisonError::into_inner);
        fetch_from_mirrors(cache, &urls, sha)
    };
    match file {
        TokenizerFile::HuggingFace { repo, sha256 } => {
            let (actual, counter) = hugging_face(repo, &fetch(sha256)?)?;
            if actual != entry.family() {
                return Err(Error::FamilyMismatch {
                    name: entry.id().to_string(),
                    declared: entry.family(),
                    actual,
                });
            }
            Ok(Box::new(counter))
        }
        TokenizerFile::Tekken { sha256 } => Ok(Box::new(stopdividingbyfour_tokenizers::tekken(
            &fetch(sha256)?,
        )?)),
        TokenizerFile::SentencePiece { sha256 } => Ok(Box::new(
            SentencePieceProcessor::from_serialized_proto(&fetch(sha256)?)?,
        )),
    }
}

pub fn raw_counts(corpus: &Corpus, counter: &dyn RawCounter) -> Result<Counts> {
    corpus
        .splits()
        .map(|(name, rows)| {
            let values = rows
                .iter()
                .map(|row| counter.count(&row.text))
                .collect::<Result<Vec<_>>>()?;
            Ok((name.to_owned(), values))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use rstest::{fixture, rstest};
    use stopdividingbyfour_registry::{ModelCatalog, ModelId};

    use super::*;
    use crate::dataset::sha256_hex;

    #[fixture]
    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[fixture]
    fn catalog() -> ModelCatalog {
        ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap()
    }

    #[rstest]
    fn unreadable_pins_fail_before_fetch(catalog: ModelCatalog, temp_dir: tempfile::TempDir) {
        let lookup = |model| {
            let resolved = catalog.resolve_text(ModelId::new(model).unwrap()).unwrap();
            (resolved.tokenizer, catalog.checkpoints(model))
        };
        for model in ["google/mt5-small", "AI-Sweden-Models/gpt-sw3-126m"] {
            let (entry, pins) = lookup(model);
            assert!(matches!(
                entry.tokenizer_file(&pins[0]),
                Some(TokenizerFile::SentencePiece { .. })
            ));
        }
        for model in ["zai-org/glm-4-9b-chat", "moonshotai/Kimi-K2-Instruct"] {
            let (entry, pins) = lookup(model);
            assert!(!pins.is_empty());
            assert!(matches!(
                file_counter(entry, pins, temp_dir.path()),
                Err(Error::NoTokenizerFile(_))
            ));
        }
        let (entry, _) = lookup("google/mt5-small");
        let mut pin = entry.label_source.clone().unwrap();
        let LabelSource::HuggingFace { file, .. } = &mut pin else {
            unreachable!()
        };
        *file = "unknown.bin".into();
        assert!(matches!(
            label_counter(entry, &pin, temp_dir.path()),
            Err(Error::NoTokenizerFile(_))
        ));
    }

    /// Counts with a tokenizer file that `catalog`'s `id` could pin.
    fn file(id: &str, data: &serde_json::Value, cache: &Path) -> Result<Box<dyn RawCounter>> {
        let bytes = data.to_string().into_bytes();
        let sha256 = sha256_hex(&bytes);
        fs::write(cache.join(&sha256), bytes).unwrap();
        let source = LabelSource::HuggingFace {
            repo: "org/example".into(),
            file: "tokenizer.json".into(),
            revision: "a".repeat(40),
            sha256,
        };
        label_counter(catalog().get(id).unwrap(), &source, cache)
    }

    #[rstest]
    fn special_strings_are_counted_as_ordinary_input_without_padding_or_truncation(
        temp_dir: tempfile::TempDir,
    ) {
        let data = serde_json::json!({
            "version": "1.0",
            "truncation": {
                "direction": "Right", "max_length": 2, "strategy": "LongestFirst", "stride": 0
            },
            "padding": {
                "strategy": {"Fixed": 8}, "direction": "Right", "pad_to_multiple_of": null,
                "pad_id": 0, "pad_type_id": 0, "pad_token": "[PAD]"
            },
            "added_tokens": [{
                "id": 1, "content": "<ref>", "single_word": false, "lstrip": false,
                "rstrip": false, "normalized": false, "special": true
            }],
            "pre_tokenizer": {"type": "WhitespaceSplit"},
            "model": {
                "type": "WordPiece", "unk_token": "<unk>", "continuing_subword_prefix": "##",
                "max_input_chars_per_word": 100, "vocab": {"<unk>": 0}
            }
        });
        let counter = file("bert-cased", &data, temp_dir.path()).unwrap();
        assert_eq!(counter.count("a<ref>b c d").unwrap(), 3);
        assert_eq!(counter.count(" ").unwrap(), 0);
    }

    #[rstest]
    #[case::bpe("qwen3")]
    #[case::unigram("t5")]
    fn the_file_must_use_the_declared_algorithm(temp_dir: tempfile::TempDir, #[case] id: &str) {
        let data = serde_json::json!({
            "version": "1.0",
            "decoder": {"type": "ByteLevel"},
            "model": {
                "type": "WordPiece", "unk_token": "[UNK]", "continuing_subword_prefix": "##",
                "max_input_chars_per_word": 100, "vocab": {"[UNK]": 0, "hello": 1}
            }
        });
        let Err(error) = file(id, &data, temp_dir.path()) else {
            panic!("{id} must reject this file");
        };
        assert!(matches!(error, Error::FamilyMismatch { .. }), "{error}");
        assert!(error.to_string().contains("contains wordpiece"), "{error}");
    }
}
