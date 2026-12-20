//! Exact labels from a real tokenizer: the token count, checked against the byte offsets where
//! tokens start.
//!
//! Every estimate means the same thing for every tokenizer: the number of tokens for raw text,
//! with no BOS/EOS, no chat template, and special-token strings such as `<|endoftext|>` counted
//! as plain text. Each labeler produces exactly that from its tokenizer's own implementation, built
//! from the file pinned in the registry (downloaded once into crates/litetok-train/cache/, sha256 checked).

use std::collections::{BTreeMap, HashMap};
use std::io::Write as _;
use std::path::Path;
use std::sync::OnceLock;

use base64::Engine as _;
use litetok_registry::{Entry, Source, TokenizerFamily, TokenizerId};
use tiktoken_rs::CoreBPE;
use tokenizers::{decoders::DecoderWrapper, models::ModelWrapper};

use crate::dataset::{sha256_hex, Corpus, Row};
use crate::error::{EligibilityError, Error, Result};

enum Labeler {
    Offsets(Box<tokenizers::Tokenizer>),
    Tiktoken {
        encoding: String,
        bpe: Box<CoreBPE>,
        pieces: Vec<Vec<u8>>,
    },
    HuggingFace {
        tokenizer: Box<tokenizers::Tokenizer>,
        pieces: Vec<Option<Vec<u8>>>,
    },
}

pub struct Sample<'a> {
    pub row: &'a Row,
    pub count: usize,
    // Training fits on `count` alone. Token starts and the rules below feed only the research
    // harnesses that compare against the boundary-table model.
    #[cfg(test)]
    starts: Vec<u8>,
}

#[cfg(test)]
impl Sample<'_> {
    pub fn context_bytes(&self) -> (&[u8], &[u8]) {
        (self.row.raw(), &self.starts)
    }
}

pub struct LabeledCorpus<'a> {
    splits: BTreeMap<&'static str, Vec<Sample<'a>>>,
    #[cfg(test)]
    pub digits: u8,
    #[cfg(test)]
    pub ignores_blank: bool,
}

impl<'a> LabeledCorpus<'a> {
    pub fn split(&self, name: &str) -> &[Sample<'a>] {
        &self.splits[name]
    }

    pub fn len(&self) -> usize {
        self.splits.values().map(Vec::len).sum()
    }
}

pub fn label_corpus<'a>(
    entry: &Entry,
    cache: &Path,
    corpus: &'a Corpus,
) -> Result<LabeledCorpus<'a>> {
    let name = entry.id();
    let labeler = Labeler::load(entry, cache)?;
    let mut splits = BTreeMap::new();
    for (split, rows) in corpus.splits() {
        let samples = rows
            .iter()
            .map(|row| {
                #[cfg(test)]
                let (count, starts) = labeler.labels(name, &row.text)?;
                #[cfg(not(test))]
                let count = labeler.labels(name, &row.text)?;
                Ok(Sample {
                    row,
                    count,
                    #[cfg(test)]
                    starts,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        splits.insert(split, samples);
    }
    if let Labeler::Tiktoken { encoding, .. } = &labeler {
        let texts = splits
            .values()
            .flatten()
            .map(|sample| sample.row.text.as_str());
        labeler.check_tiktoken(encoding, texts)?;
    }
    Ok(LabeledCorpus {
        splits,
        #[cfg(test)]
        digits: digit_rule(&labeler),
        #[cfg(test)]
        ignores_blank: matches!(labeler, Labeler::Offsets(_))
            && [" ", "\t", "\n", "\r", " \r\n\t  "]
                .iter()
                .all(|s| labeler.count(s) == 0),
    })
}

/// tiktoken's split patterns, by encoding. The rank file alone does not define a tokenizer.
/// Copied from tiktoken_ext/openai_public.py (tiktoken 0.14.0); `check_tiktoken` compares the
/// result with tiktoken-rs's own copy of the encoding on every corpus row.
fn tiktoken_pattern(encoding: &str) -> Option<&'static str> {
    match encoding {
        "cl100k_base" => Some(
            r"'(?i:[sdmt]|ll|ve|re)|[^\r\n\p{L}\p{N}]?+\p{L}++|\p{N}{1,3}+| ?[^\s\p{L}\p{N}]++[\r\n]*+|\s++$|\s*[\r\n]|\s+(?!\S)|\s",
        ),
        "o200k_base" => Some(tiktoken_rs::O200K_BASE_PAT_STR),
        _ => None,
    }
}

pub(crate) fn fetch(cache: &Path, url: &str, sha256: &str) -> Result<Vec<u8>> {
    let path = cache.join(sha256);
    if let Ok(data) = std::fs::read(&path) {
        if sha256_hex(&data) == sha256 {
            return Ok(data);
        }
    }
    eprintln!("downloading {url}");
    let mut response = ureq::get(url)
        .header("User-Agent", "litetok-training")
        .call()
        .map_err(|e| Error::Fetch {
            url: url.to_owned(),
            message: e.to_string(),
        })?;
    let data = response
        .body_mut()
        .with_config()
        .limit(1 << 30)
        .read_to_vec()
        .map_err(|e| Error::Fetch {
            url: url.to_owned(),
            message: e.to_string(),
        })?;
    let actual = sha256_hex(&data);
    if actual != sha256 {
        return Err(Error::DigestMismatch {
            url: url.to_owned(),
            actual,
            expected: sha256.to_owned(),
        });
    }
    std::fs::create_dir_all(cache)?;
    let mut tmp = tempfile::NamedTempFile::new_in(cache)?;
    tmp.write_all(&data)?;
    tmp.persist(&path).map_err(|e| e.error)?;
    Ok(data)
}

/// Inverse of GPT-2's bytes_to_unicode, used by Hugging Face ByteLevel tokenizers.
fn byte_decoder() -> &'static HashMap<char, u8> {
    static DECODER: OnceLock<HashMap<char, u8>> = OnceLock::new();
    DECODER.get_or_init(|| {
        let mut printable: Vec<u32> = (u32::from('!')..=u32::from('~'))
            .chain(u32::from('¡')..=u32::from('¬'))
            .chain(u32::from('®')..=u32::from('ÿ'))
            .collect();
        let mut chars = printable.clone();
        let mut n = 0;
        for b in 0..256u32 {
            if !printable.contains(&b) {
                printable.push(b);
                chars.push(256 + n);
                n += 1;
            }
        }
        printable
            .iter()
            .zip(&chars)
            .map(|(&b, &c)| (char::from_u32(c).unwrap(), b as u8))
            .collect()
    })
}

fn uses_byte_level(decoder: &DecoderWrapper) -> bool {
    match decoder {
        DecoderWrapper::ByteLevel(_) => true,
        DecoderWrapper::Sequence(seq) => seq.get_decoders().iter().any(uses_byte_level),
        _ => false,
    }
}

type TiktokenRanks<S> = (HashMap<Vec<u8>, u32, S>, Vec<Vec<u8>>);

fn parse_tiktoken_ranks<S: std::hash::BuildHasher + Default>(
    name: &str,
    data: &[u8],
) -> Result<TiktokenRanks<S>> {
    let text = std::str::from_utf8(data).map_err(|e| Error::TiktokenRankFile {
        name: name.to_owned(),
        message: format!("invalid UTF-8: {e}"),
    })?;
    let mut ranks = HashMap::default();
    let mut pieces = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        let (token, rank) = line
            .split_once(' ')
            .ok_or_else(|| Error::TiktokenRankFile {
                name: name.to_owned(),
                message: format!("line {}: missing space separator", line_no + 1),
            })?;
        let token = base64::engine::general_purpose::STANDARD
            .decode(token)
            .map_err(|e| Error::TiktokenRankFile {
                name: name.to_owned(),
                message: format!("line {}: invalid base64: {e}", line_no + 1),
            })?;
        let rank: u32 = rank.parse().map_err(|e| Error::TiktokenRankFile {
            name: name.to_owned(),
            message: format!("line {}: invalid rank: {e}", line_no + 1),
        })?;
        if pieces.len() <= rank as usize {
            pieces.resize(rank as usize + 1, Vec::new());
        }
        pieces[rank as usize] = token.clone();
        ranks.insert(token, rank);
    }
    Ok((ranks, pieces))
}

pub(crate) fn raw_tokenizer(name: &str, data: &[u8]) -> Result<tokenizers::Tokenizer> {
    let mut tokenizer = tokenizers::Tokenizer::from_bytes(data).map_err(|source| {
        EligibilityError::InvalidTokenizerFile {
            name: name.into(),
            source,
        }
    })?;
    tokenizer.set_encode_special_tokens(true);
    tokenizer.with_truncation(None).map_err(Error::Tokenizer)?;
    tokenizer.with_padding(None);
    Ok(tokenizer)
}

impl Labeler {
    fn load(entry: &Entry, cache: &Path) -> Result<Labeler> {
        let name = entry.id().as_str().to_owned();
        match &entry.source {
            Source::SingleUserCounts { .. } => {
                Err(EligibilityError::NoTokenBoundaries { name }.into())
            }
            Source::Tiktoken {
                encoding,
                url,
                sha256,
            } => {
                let pattern =
                    tiktoken_pattern(encoding).ok_or_else(|| EligibilityError::NoSplitPattern {
                        name: name.clone(),
                        encoding: encoding.clone(),
                    })?;
                let data = fetch(cache, url, sha256)?;
                let (ranks, pieces) = parse_tiktoken_ranks(&name, &data)?;
                let bpe = CoreBPE::new(ranks, HashMap::default(), pattern).map_err(|e| {
                    Error::TiktokenRankFile {
                        name: name.clone(),
                        message: e.to_string(),
                    }
                })?;
                Ok(Labeler::Tiktoken {
                    encoding: encoding.to_owned(),
                    bpe: Box::new(bpe),
                    pieces,
                })
            }
            Source::HuggingFace {
                repo,
                revision,
                file,
                sha256,
            } => {
                let url = format!("https://huggingface.co/{repo}/resolve/{revision}/{file}");
                let data = fetch(cache, &url, sha256)?;
                let tokenizer = raw_tokenizer(&name, &data)?;
                let actual = match tokenizer.get_model() {
                    ModelWrapper::BPE(_) => TokenizerFamily::Bpe,
                    ModelWrapper::WordPiece(_) => TokenizerFamily::WordPiece,
                    ModelWrapper::Unigram(_) => TokenizerFamily::Unigram,
                    ModelWrapper::WordLevel(_) => TokenizerFamily::WordLevel,
                };
                if actual != entry.family {
                    return Err(EligibilityError::FamilyMismatch {
                        name,
                        declared: entry.family,
                        actual,
                    }
                    .into());
                }
                if matches!(
                    actual,
                    TokenizerFamily::WordPiece | TokenizerFamily::Unigram
                ) {
                    return Ok(Labeler::Offsets(Box::new(tokenizer)));
                }
                if actual != TokenizerFamily::Bpe {
                    return Err(EligibilityError::UnsupportedFamily {
                        name,
                        family: actual,
                    }
                    .into());
                }
                if !tokenizer.get_decoder().is_some_and(uses_byte_level) {
                    return Err(EligibilityError::NotByteLevel { name }.into());
                }
                let decoder = byte_decoder();
                let vocab = tokenizer.get_vocab(true);
                let size = vocab.values().max().map_or(0, |&m| m as usize + 1);
                let mut pieces = vec![None; size];
                for (token, id) in vocab {
                    // Added tokens written as plain text have no byte form; they are never
                    // emitted while special tokens are encoded as text.
                    pieces[id as usize] = token.chars().map(|c| decoder.get(&c).copied()).collect();
                }
                Ok(Labeler::HuggingFace {
                    tokenizer: Box::new(tokenizer),
                    pieces,
                })
            }
        }
    }

    fn ids(&self, text: &str) -> Result<Vec<u32>> {
        match self {
            Labeler::Tiktoken { bpe, .. } => Ok(bpe.encode_ordinary(text)),
            Labeler::HuggingFace { tokenizer, .. } | Labeler::Offsets(tokenizer) => Ok(tokenizer
                .encode(text, false)
                .map_err(Error::Tokenizer)?
                .get_ids()
                .to_vec()),
        }
    }

    fn piece(&self, id: u32) -> Option<&[u8]> {
        match self {
            Labeler::Offsets(_) => None,
            Labeler::Tiktoken { pieces, .. } => pieces.get(id as usize).map(Vec::as_slice),
            Labeler::HuggingFace { pieces, .. } => pieces.get(id as usize)?.as_deref(),
        }
    }

    #[cfg(test)]
    fn count(&self, text: &str) -> usize {
        self.ids(text).unwrap().len()
    }

    /// Exact count (and binary starts in original byte coordinates under `cfg(test)`).
    /// Offset-based tokenizers can skip bytes or emit several tokens at the same position.
    #[cfg(test)]
    fn labels(&self, id: TokenizerId<'_>, text: &str) -> Result<(usize, Vec<u8>)> {
        let name = || id.as_str().to_owned();
        let raw = text.as_bytes();
        if let Labeler::Offsets(tokenizer) = self {
            let encoding = tokenizer.encode(text, false).map_err(Error::Tokenizer)?;
            let mut starts = vec![0; raw.len()];
            for &(start, end) in encoding.get_offsets() {
                if start >= end || end > raw.len() {
                    return Err(EligibilityError::InvalidOffsets {
                        name: name(),
                        start,
                        end,
                    }
                    .into());
                }
                // Normalization can map several tokens to the same original byte.
                // The context target is binary; the regression target retains the full count.
                starts[start] = 1;
            }
            return Ok((encoding.len(), starts));
        }
        let ids = self.ids(text)?;
        let mut starts = vec![0u8; raw.len()];
        let mut pos = 0;
        let preview: String = text.chars().take(40).collect();
        for &token in &ids {
            let piece = self
                .piece(token)
                .ok_or_else(|| EligibilityError::NoByteForm {
                    name: name(),
                    id: token,
                    preview: preview.clone(),
                })?;
            if piece.is_empty() {
                return Err(EligibilityError::EmptyToken {
                    name: name(),
                    preview,
                }
                .into());
            }
            if raw.get(pos..pos + piece.len()) != Some(piece) {
                return Err(EligibilityError::BytesMismatch {
                    name: name(),
                    preview,
                }
                .into());
            }
            starts[pos] = 1;
            pos += piece.len();
        }
        if pos != raw.len() {
            return Err(EligibilityError::Uncovered {
                name: name(),
                preview,
            }
            .into());
        }
        Ok((ids.len(), starts))
    }

    /// Exact count with full byte-coverage verification (no `starts` allocation in production).
    #[cfg(not(test))]
    fn labels(&self, id: TokenizerId<'_>, text: &str) -> Result<usize> {
        let name = || id.as_str().to_owned();
        let raw = text.as_bytes();
        if let Labeler::Offsets(tokenizer) = self {
            let encoding = tokenizer.encode(text, false).map_err(Error::Tokenizer)?;
            for &(start, end) in encoding.get_offsets() {
                if start >= end || end > raw.len() {
                    return Err(EligibilityError::InvalidOffsets {
                        name: name(),
                        start,
                        end,
                    }
                    .into());
                }
            }
            return Ok(encoding.len());
        }
        let ids = self.ids(text)?;
        let mut pos = 0;
        let preview: String = text.chars().take(40).collect();
        for &token in &ids {
            let piece = self
                .piece(token)
                .ok_or_else(|| EligibilityError::NoByteForm {
                    name: name(),
                    id: token,
                    preview: preview.clone(),
                })?;
            if piece.is_empty() {
                return Err(EligibilityError::EmptyToken {
                    name: name(),
                    preview,
                }
                .into());
            }
            if raw.get(pos..pos + piece.len()) != Some(piece) {
                return Err(EligibilityError::BytesMismatch {
                    name: name(),
                    preview,
                }
                .into());
            }
            pos += piece.len();
        }
        if pos != raw.len() {
            return Err(EligibilityError::Uncovered {
                name: name(),
                preview,
            }
            .into());
        }
        Ok(ids.len())
    }

    /// For tiktoken encodings, tiktoken-rs ships its own copy; both must count alike.
    fn check_tiktoken<'a>(
        &self,
        encoding: &str,
        texts: impl Iterator<Item = &'a str>,
    ) -> Result<()> {
        let reference = match encoding {
            "cl100k_base" => tiktoken_rs::cl100k_base(),
            "o200k_base" => tiktoken_rs::o200k_base(),
            _ => return Ok(()),
        }
        .map_err(|e| Error::TiktokenReferenceLoad {
            encoding: encoding.to_owned(),
            message: e.to_string(),
        })?;
        for text in texts {
            if self.ids(text)? != reference.encode_ordinary(text) {
                return Err(Error::TiktokenReferenceMismatch {
                    encoding: encoding.to_owned(),
                    preview: text.chars().take(40).collect(),
                });
            }
        }
        Ok(())
    }
}

/// SplitMix64, for reproducible random digit strings.
#[cfg(test)]
struct Rng(u64);

#[cfg(test)]
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// The group size g such that an input of n ASCII digits is exactly ceil(n / g) tokens, or 0.
/// Checked on every digit string up to four digits and 50 random strings of each length up to 64.
/// The table model applied the rule only to inputs made entirely of ASCII digits.
#[cfg(test)]
fn digit_rule(labeler: &Labeler) -> u8 {
    let mut cases = Vec::new();
    let mut rng = Rng(20_261_203);
    for n in 1..=64usize {
        if n <= 4 {
            for v in 0..10usize.pow(n as u32) {
                cases.push(format!("{v:0n$}"));
            }
        } else {
            for _ in 0..50 {
                cases.push(
                    (0..n)
                        .map(|_| char::from(b'0' + (rng.next() % 10) as u8))
                        .collect::<String>(),
                );
            }
        }
    }
    for g in [3usize, 1, 2, 4] {
        if cases
            .iter()
            .all(|s| labeler.count(s) == s.len().div_ceil(g))
        {
            return g as u8;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use litetok_registry::Registry;

    #[test]
    fn validates_the_algorithm_even_with_a_byte_level_decoder() {
        let dir = tempfile::tempdir().unwrap();
        let mut tokenizer =
            tokenizers::Tokenizer::new(tokenizers::models::wordpiece::WordPiece::default());
        tokenizer.with_decoder(Some(tokenizers::decoders::byte_level::ByteLevel::default()));
        let data = tokenizer.to_string(false).unwrap();
        let pin = sha256_hex(data.as_bytes());
        std::fs::write(dir.path().join(&pin), data).unwrap();
        std::fs::create_dir(dir.path().join("bert")).unwrap();
        let path = dir.path().join("bert").join(litetok_registry::MANIFEST);
        for (family, reason) in [
            ("bpe", "tokenizer file contains wordpiece"),
            ("unigram", "tokenizer file contains wordpiece"),
        ] {
            let manifest = format!("family = {family:?}\n[source]\ntype = \"huggingface\"\nrepo = \"test/bert\"\nrevision = \"test\"\nfile = \"tokenizer.json\"\nsha256 = {pin:?}");
            std::fs::write(&path, manifest).unwrap();
            let registry = Registry::read(dir.path()).unwrap();
            let err = Labeler::load(registry.get("bert").unwrap(), dir.path())
                .err()
                .expect("BPE labeler must reject this file");
            assert!(matches!(
                err,
                Error::Eligibility(EligibilityError::FamilyMismatch { .. })
            ));
            assert!(err.to_string().contains(reason), "{err}");
        }
    }

    #[test]
    fn corrupt_tiktoken_rank_file_returns_operational_error() {
        type DefaultMap = HashMap<Vec<u8>, u32>;
        let err =
            parse_tiktoken_ranks::<std::hash::RandomState>("cl100k_base", b"not-a-valid-line")
                .unwrap_err();
        assert!(matches!(err, Error::TiktokenRankFile { .. }), "{err}");
        let err: Result<(DefaultMap, _)> = parse_tiktoken_ranks("cl100k_base", b"!!! 0");
        assert!(matches!(err, Err(Error::TiktokenRankFile { .. })));
        let err: Result<(DefaultMap, _)> = parse_tiktoken_ranks("cl100k_base", b"YQ== notanumber");
        assert!(matches!(err, Err(Error::TiktokenRankFile { .. })));
    }
}
