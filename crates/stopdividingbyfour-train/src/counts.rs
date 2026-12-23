use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use rayon::prelude::*;
use sentencepiece::SentencePieceProcessor;
use serde::Serialize;
use stopdividingbyfour_registry::{
    sources::TokenizerFile, CatalogEntry, LabelSource, ModelCatalog, ModelId, ModelRegistry,
    Registry, TokenizerId,
};
use stopdividingbyfour_tokenizers::{count_raw, fetch_from_mirrors, tiktoken};

use crate::{
    cli::Targets,
    dataset::{sha256_hex, Corpus},
    error::{Error, Result},
    labels, workspace,
};

fn catalog() -> Result<ModelCatalog> {
    Ok(ModelCatalog::read(ModelCatalog::bundled_dir())?)
}

fn lookup<'a>(catalog: &'a ModelCatalog, model: &str) -> Result<&'a CatalogEntry> {
    ModelId::new(model)
        .and_then(|model| catalog.resolve_text(model))
        .map(|target| target.tokenizer)
        .ok_or_else(|| Error::UnknownModel(model.into()))
}

pub fn resolve(models: &[String]) -> Result<()> {
    let catalog = catalog()?;
    let resolver = stopdividingbyfour_tokenizers::resolver::resolver(&catalog);
    for model in models {
        let result = resolver
            .lookup(model)?
            .ok_or_else(|| Error::UnknownModel(model.clone()))?;
        println!("{model}\t{}", result.tokenizer);
    }
    Ok(())
}

fn select(
    catalog: &ModelCatalog,
    targets: Targets,
) -> Result<BTreeMap<TokenizerId<'_>, &LabelSource>> {
    let entries = match targets {
        Targets::AllMeasured => catalog
            .entries()
            .filter(|entry| entry.label_source.is_some())
            .collect::<Vec<_>>(),
        Targets::Models(models) => models
            .iter()
            .map(|model| lookup(catalog, model))
            .collect::<Result<_>>()?,
        Targets::Tokenizers(ids) => ids
            .into_iter()
            .map(|id| catalog.get(&id).ok_or(Error::UnknownTokenizer(id)))
            .collect::<Result<_>>()?,
    };
    entries
        .into_iter()
        .map(|entry| {
            let id = entry.id();
            let source = entry
                .label_source
                .as_ref()
                .ok_or_else(|| Error::NoLabelSource(id.to_string()))?;
            Ok((id, source))
        })
        .collect()
}

pub use crate::labels::RawCounter;

struct Tiktoken(&'static tiktoken_rs::CoreBPE);

impl RawCounter for Tiktoken {
    fn count(&self, text: &str) -> Result<usize> {
        Ok(self.0.encode_ordinary(text).len())
    }
}

pub(crate) struct HuggingFace(pub tokenizers::Tokenizer);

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

fn counter(
    entry: &CatalogEntry,
    source: &LabelSource,
    cache: &Path,
) -> Result<Box<dyn RawCounter>> {
    if let LabelSource::RawTextCounts { model } = source {
        return Err(Error::NoLabelSource(model.clone()));
    }
    if let LabelSource::Tiktoken { encoding } = source {
        let bpe = tiktoken(encoding).ok_or_else(|| Error::TiktokenReferenceLoad {
            encoding: encoding.clone(),
            message: "unsupported encoding".into(),
        })?;
        return Ok(Box::new(Tiktoken(bpe)));
    }
    file_counter(entry, std::slice::from_ref(source), cache)
}

/// The catalog groups mirrors by digest. Use the same parser for label generation
/// and for checking whether a second file can reuse a fit.
pub(crate) fn file_counter(
    entry: &CatalogEntry,
    pins: &[LabelSource],
    cache: &Path,
) -> Result<Box<dyn RawCounter>> {
    let file = pins
        .first()
        .and_then(|pin| entry.tokenizer_file(pin))
        .ok_or_else(|| {
            Error::Discovery(format!(
                "{}: missing or unsupported tokenizer file pin",
                entry.id()
            ))
        })?;
    let urls: Vec<_> = pins.iter().filter_map(LabelSource::url).collect();
    let fetch = |sha: &str| fetch_from_mirrors(cache, &urls, sha);
    match file {
        TokenizerFile::HuggingFace { repo, sha256 } => Ok(Box::new(HuggingFace(
            labels::raw_tokenizer(repo, &fetch(sha256)?)?,
        ))),
        TokenizerFile::Tekken { sha256 } => Ok(Box::new(stopdividingbyfour_tokenizers::tekken(
            &fetch(sha256)?,
        )?)),
        TokenizerFile::SentencePiece { sha256 } => Ok(Box::new(
            SentencePieceProcessor::from_serialized_proto(&fetch(sha256)?)?,
        )),
    }
}

#[derive(Serialize)]
struct Labels<'a> {
    tokenizer_id: &'a str,
    source: &'a LabelSource,
    corpus_sha256: &'a str,
    fixtures_sha256: String,
    counts: BTreeMap<&'static str, Vec<usize>>,
}

pub(crate) fn raw_counts(
    corpus: &Corpus,
    counter: &dyn RawCounter,
) -> Result<BTreeMap<&'static str, Vec<usize>>> {
    corpus
        .splits()
        .map(|(name, rows)| {
            let values = rows
                .iter()
                .map(|row| counter.count(&row.text))
                .collect::<Result<Vec<_>>>()?;
            Ok((name, values))
        })
        .collect()
}

fn write_labels(
    corpus: &Corpus,
    id: TokenizerId<'_>,
    source: &LabelSource,
    counter: &dyn RawCounter,
    out: &Path,
) -> Result<()> {
    let counts = raw_counts(corpus, counter)?;
    let labels = Labels {
        tokenizer_id: id.as_str(),
        source,
        corpus_sha256: &corpus.sha256,
        fixtures_sha256: sha256_hex(include_bytes!("../data/fixtures.jsonl")),
        counts,
    };
    let mut bytes = serde_json::to_vec(&labels)?;
    bytes.push(b'\n');
    save_labels(id, &bytes, out)
}

fn save_labels(id: TokenizerId<'_>, bytes: &[u8], out: &Path) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(out)?;
    file.write_all(bytes)?;
    let path = out.join(format!("{id}.json"));
    file.persist(&path).map_err(|e| e.error)?;
    println!("{}", path.display());
    Ok(())
}

pub fn generate(targets: Targets, out: &Path) -> Result<()> {
    let catalog = catalog()?;
    let all = matches!(targets, Targets::AllMeasured);
    let selected = select(&catalog, targets)?;
    let training = Path::new(env!("CARGO_MANIFEST_DIR"));
    let corpus = workspace::load_corpus(training)?;
    let cache = training.join("cache");
    std::fs::create_dir_all(out)?;
    selected.into_par_iter().try_for_each(|(id, source)| {
        if let LabelSource::RawTextCounts { .. } = source {
            let registry = Registry::read(Registry::bundled_dir())?;
            catalog.validate_estimators(&registry)?;
            let entry = registry
                .get(id.as_str())
                .ok_or_else(|| Error::Unregistered(id.to_string()))?;
            let labels = crate::sources::Reference::hosted(entry, &corpus);
            let Some((_, bytes)) = crate::skip_unmeasured(labels, all)? else {
                return Ok(());
            };
            return save_labels(id, &bytes, out);
        }
        let entry = catalog
            .get(id.as_str())
            .expect("selected from this catalog");
        let counter = counter(entry, source, &cache)?;
        write_labels(&corpus, id, source, counter.as_ref(), out)
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use rstest::{fixture, rstest};

    use super::*;
    use crate::dataset;

    #[fixture]
    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn hub_models_require_complete_evidence_and_unknown_files_fail_before_fetch() {
        let catalog = catalog().unwrap();
        for model in ["google/mt5-small", "AI-Sweden-Models/gpt-sw3-126m"] {
            let entry = lookup(&catalog, model).unwrap();
            let pin = &catalog.checkpoints(model)[0];
            assert!(matches!(
                entry.tokenizer_file(pin),
                Some(TokenizerFile::SentencePiece { .. })
            ));
        }

        let cache = tempfile::tempdir().unwrap();
        for model in ["zai-org/glm-4-9b-chat", "moonshotai/Kimi-K2-Instruct"] {
            let entry = lookup(&catalog, model).unwrap();
            let pins = catalog.checkpoints(model);
            assert!(!pins.is_empty());
            assert!(matches!(
                file_counter(entry, pins, cache.path()),
                Err(Error::Discovery(_))
            ));
        }

        let entry = lookup(&catalog, "google/mt5-small").unwrap();
        let mut pin = entry.label_source.clone().unwrap();
        let LabelSource::HuggingFace { file, .. } = &mut pin else {
            unreachable!()
        };
        *file = "unknown.bin".into();
        assert!(matches!(
            counter(entry, &pin, cache.path()),
            Err(Error::Discovery(_))
        ));
    }

    #[rstest]
    fn model_aliases_select_one_source_and_unmeasured_models_cannot_generate_labels(
        temp_dir: tempfile::TempDir,
    ) {
        let bpe = temp_dir.path().join("bpe");
        fs::create_dir(&bpe).unwrap();
        let manifest = format!(
            r#"
evidence = "measured"
label_source = "p50k_base"
text_counts_sha256 = "{}"

[[source]]
kind = 'tiktoken'
encoding = "p50k_base"
models = ["first", "second"]
prefixes = ["first-"]
"#,
            "c".repeat(64)
        );
        fs::write(bpe.join("example.toml"), manifest).unwrap();
        fs::write(
            bpe.join("other.toml"),
            "evidence = 'documented'\n[[source]]\nkind = 'provider'\nreference = 'https://example.com'\nmodels = ['example']",
        )
        .unwrap();
        let catalog = ModelCatalog::read(temp_dir.path()).unwrap();
        let aliases = Targets::Models(vec!["first".into(), "first-latest".into(), "second".into()]);
        let selected = select(&catalog, aliases).unwrap();
        assert_eq!(selected.len(), 1);
        assert_eq!(
            selected,
            select(&catalog, Targets::Tokenizers(vec!["example".into()])).unwrap()
        );
        assert_eq!(selected, select(&catalog, Targets::AllMeasured).unwrap());
        assert!(
            matches!(select(&catalog, Targets::Models(vec!["example".into()])),Err(Error::NoLabelSource(id)) if id == "other")
        );
        assert!(matches!(
            select(&catalog, Targets::Models(vec!["missing".into()])),
            Err(Error::UnknownModel(_))
        ));
    }

    #[rstest]
    fn exported_counts_follow_the_dataset_and_include_fixtures(temp_dir: tempfile::TempDir) {
        let file = temp_dir.path().join("samples.jsonl");
        let docs = ["train", "test", "validation", "calibration"].map(|split| {
            serde_json::json!({
                "source": split, "domain": "example", "split": split,
                "samples": [["small", split], ["long", format!("{} {split}", "The quick brown fox ".repeat(50))]]
            }).to_string()
        });
        fs::write(file, docs.join("\n")).unwrap();
        let corpus = dataset::load(
            dataset::source(None, temp_dir.path()).unwrap().as_ref(),
            None,
        )
        .unwrap();
        let id = TokenizerId::new("example").unwrap();
        let source = LabelSource::Tiktoken {
            encoding: "p50k_base".into(),
        };
        let out = temp_dir.path();
        let catalog = catalog().unwrap();
        let counter = counter(catalog.get("p50k_base").unwrap(), &source, out).unwrap();
        write_labels(&corpus, id, &source, counter.as_ref(), out).unwrap();
        let bytes = fs::read(out.join("example.json")).unwrap();
        let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(data["tokenizer_id"], id.as_str());
        assert_eq!(data["corpus_sha256"], corpus.sha256);
        let encoder = tiktoken_rs::p50k_base_singleton();
        for (split, rows) in corpus.splits() {
            let expected: Vec<_> = rows
                .iter()
                .map(|row| encoder.encode_ordinary(&row.text).len())
                .collect();
            assert_eq!(data["counts"][split], serde_json::json!(expected));
        }
    }

    #[rstest]
    fn write_labels_writes_fake_raw_counter_counts_in_split_order(temp_dir: tempfile::TempDir) {
        struct ByteLenCounter;
        impl RawCounter for ByteLenCounter {
            fn count(&self, text: &str) -> Result<usize> {
                Ok(text.len())
            }
        }

        let file = temp_dir.path().join("samples.jsonl");
        let docs = ["train", "test", "validation", "calibration"].map(|split| {
            serde_json::json!({
                "source": split, "domain": "example", "split": split,
                "samples": [["small", split], ["long", format!("{split}-extra")]]
            })
            .to_string()
        });
        fs::write(file, docs.join("\n")).unwrap();
        let corpus = dataset::load(
            dataset::source(None, temp_dir.path()).unwrap().as_ref(),
            None,
        )
        .unwrap();
        let id = TokenizerId::new("fake").unwrap();
        let source = LabelSource::Tiktoken {
            encoding: "p50k_base".into(),
        };
        write_labels(&corpus, id, &source, &ByteLenCounter, temp_dir.path()).unwrap();
        let bytes = fs::read(temp_dir.path().join("fake.json")).unwrap();
        let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        for (split, rows) in corpus.splits() {
            let expected: Vec<_> = rows.iter().map(|row| row.text.len()).collect();
            assert_eq!(data["counts"][split], serde_json::json!(expected));
        }
    }

    #[rstest]
    fn every_measured_tokenizer_has_current_labels_for_each_split() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let source = dataset::source(None, &root.join("corpus")).unwrap();
        let corpus = dataset::load(source.as_ref(), None).unwrap();
        let fixtures = sha256_hex(include_bytes!("../data/fixtures.jsonl"));
        let catalog = catalog().unwrap();
        let mut pending = select(&catalog, Targets::AllMeasured).unwrap();
        let registry = Registry::read(Registry::bundled_dir()).unwrap();
        let mut trained = Vec::new();
        let mut unassigned = Vec::new();
        for entry in fs::read_dir(root.join("labels")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let bytes = fs::read(&path).unwrap();
            let mut data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            let stem = path.file_stem().unwrap().to_str().unwrap();
            let family = catalog.get(stem).unwrap();
            let id = family.id();
            let source = pending
                .remove(&id)
                .unwrap_or_else(|| panic!("unexpected labels for {id}"));
            assert_eq!(data["tokenizer_id"], stem);
            assert_eq!(data["source"], serde_json::json!(source), "{id}");
            if matches!(source, LabelSource::RawTextCounts { .. }) {
                let entry = registry.get(stem).unwrap();
                crate::sources::Reference::hosted(entry, &corpus).unwrap();
            }
            assert_eq!(data["corpus_sha256"], corpus.sha256, "{id}");
            assert_eq!(data["fixtures_sha256"], fixtures, "{id}");
            for (split, rows) in corpus.splits() {
                let counts = data["counts"][split].as_array().unwrap();
                assert_eq!(counts.len(), rows.len(), "{id} {split}");
                assert!(counts.iter().all(serde_json::Value::is_u64), "{id} {split}");
            }
            if family.estimator.is_none() {
                unassigned.push((id, data["counts"].take()));
            } else if registry
                .get(stem)
                .is_some_and(|fit| fit.request_model().is_none())
            {
                trained.push((id, data["counts"].take()));
            }
        }
        assert!(
            pending.is_empty(),
            "missing labels for {:?}",
            pending.keys()
        );
        let mut matches = Vec::new();
        for (id, counts) in unassigned {
            for (fit, reference) in &trained {
                if counts == *reference {
                    matches.push(format!("{id} matches {fit}"));
                }
            }
        }
        matches.sort();
        assert!(
            matches.is_empty(),
            "missing estimators: {}. Verify every pin with the sources command",
            matches.join(", ")
        );
    }

    #[rstest]
    fn special_strings_are_counted_as_ordinary_input_without_padding_or_truncation(
        temp_dir: tempfile::TempDir,
    ) {
        use tokenizers_offsets::models::wordlevel::WordLevel;
        use tokenizers_offsets::pre_tokenizers::whitespace::WhitespaceSplit;
        use tokenizers_offsets::{
            AddedToken, PaddingParams, PaddingStrategy, Tokenizer, TruncationParams,
        };

        let mut tokenizer = Tokenizer::new(
            WordLevel::builder()
                .vocab([("<unk>".to_owned(), 0)].into_iter().collect())
                .unk_token("<unk>".into())
                .build()
                .unwrap(),
        );
        tokenizer.with_pre_tokenizer(Some(WhitespaceSplit));
        tokenizer
            .add_special_tokens([AddedToken::from("<ref>", true)])
            .unwrap();
        tokenizer.with_padding(Some(PaddingParams {
            strategy: PaddingStrategy::Fixed(8),
            ..Default::default()
        }));
        tokenizer
            .with_truncation(Some(TruncationParams {
                max_length: 2,
                ..Default::default()
            }))
            .unwrap();
        let bytes = tokenizer.to_string(false).unwrap().into_bytes();
        let source = LabelSource::HuggingFace {
            repo: "org/example".into(),
            file: "tokenizer.json".into(),
            revision: "a".repeat(40),
            sha256: sha256_hex(&bytes),
        };
        fs::write(temp_dir.path().join(sha256_hex(&bytes)), bytes).unwrap();
        let catalog = catalog().unwrap();
        let counter = counter(catalog.get("qwen3").unwrap(), &source, temp_dir.path()).unwrap();
        assert_eq!(counter.count("a<ref>b c d").unwrap(), 3);
        assert_eq!(counter.count(" ").unwrap(), 0);
    }
}
