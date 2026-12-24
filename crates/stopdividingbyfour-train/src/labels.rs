//! Exact labels from a real tokenizer: the token count, checked against the byte offsets where
//! tokens start.
//!
//! Every estimate means the same thing for every tokenizer: the number of tokens for raw text,
//! with no BOS/EOS, no chat template, and special-token strings such as `<|endoftext|>` counted
//! as plain text. The registry pins either the local tokenizer file or raw counts measured by a
//! hosted tokenizer on the frozen corpus.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::OnceLock;

use base64::Engine as _;
use stopdividingbyfour_registry::{Entry, Source, TokenizerFamily, TokenizerId};
use stopdividingbyfour_tokenizers::{count_raw, fetch, raw_options, tiktoken};
use tiktoken_rs::CoreBPE;
use tokenizers::decoders::Decoder;

use crate::dataset::{Corpus, Row};
use crate::error::{EligibilityError, Error, Result};

/// Counts tokens in raw text with no BOS/EOS, chat template, padding, or truncation,
/// treating special-token strings as plain text.
pub trait RawCounter {
    fn count(&self, text: &str) -> Result<usize>;
}

/// A [`RawCounter`] that also verifies token byte boundaries (and records token start offsets
/// when `starts` is provided).
pub trait TokenLabeler: RawCounter {
    fn label(&self, id: TokenizerId<'_>, text: &str, starts: Option<&mut [u8]>) -> Result<usize>;

    /// Whether offset-based normalization can map blank-only strings to zero tokens.
    #[cfg(test)]
    fn can_ignore_blank(&self) -> bool {
        false
    }

    /// Optional post-labeling cross-check over every corpus row (used by tiktoken encodings).
    fn verify_corpus(&self, _texts: &mut dyn Iterator<Item = &str>) -> Result<()> {
        Ok(())
    }
}

struct OffsetLabeler(tokenizers_offsets::Tokenizer);

struct TiktokenLabeler {
    encoding: String,
    bpe: Box<CoreBPE>,
    pieces: Vec<Vec<u8>>,
}

struct HuggingFaceByteLabeler {
    tokenizer: tokenizers::Tokenizer,
    pieces: Vec<Option<Vec<u8>>>,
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
    if matches!(entry.source, Source::RawTextCounts { .. }) {
        let (labels, _) = crate::sources::Reference::hosted(entry, corpus)?;
        let mut splits = BTreeMap::new();
        for (split, rows) in corpus.splits() {
            let samples = rows
                .iter()
                .zip(&labels.counts[split])
                .map(|(row, &count)| Sample {
                    row,
                    count,
                    #[cfg(test)]
                    starts: Vec::new(),
                })
                .collect();
            splits.insert(split, samples);
        }
        return Ok(LabeledCorpus {
            splits,
            #[cfg(test)]
            digits: 0,
            #[cfg(test)]
            ignores_blank: false,
        });
    }
    let name = entry.id();
    let labeler = load_labeler(entry, cache)?;
    let mut splits = BTreeMap::new();
    for (split, rows) in corpus.splits() {
        let samples = rows
            .iter()
            .map(|row| {
                #[cfg(test)]
                let (count, starts) = {
                    let mut starts = vec![0u8; row.raw().len()];
                    let count = labeler.label(name, &row.text, Some(&mut starts))?;
                    (count, starts)
                };
                #[cfg(not(test))]
                let count = labeler.label(name, &row.text, None)?;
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
    let mut texts = splits
        .values()
        .flatten()
        .map(|sample| sample.row.text.as_str());
    labeler.verify_corpus(&mut texts)?;
    Ok(LabeledCorpus {
        splits,
        #[cfg(test)]
        digits: digit_rule(labeler.as_ref()),
        #[cfg(test)]
        ignores_blank: labeler.can_ignore_blank()
            && [" ", "\t", "\n", "\r", " \r\n\t  "]
                .iter()
                .all(|s| labeler.count(s).unwrap() == 0),
    })
}

/// tiktoken's split patterns, by encoding. The rank file alone does not define a tokenizer.
/// Copied from tiktoken_ext/openai_public.py (tiktoken 0.14.0). `TiktokenLabeler::verify_corpus`
/// compares the result with tiktoken-rs's own copy of the encoding on every corpus row.
fn tiktoken_pattern(encoding: &str) -> Option<&'static str> {
    match encoding {
        "cl100k_base" => Some(
            r"'(?i:[sdmt]|ll|ve|re)|[^\r\n\p{L}\p{N}]?+\p{L}++|\p{N}{1,3}+| ?[^\s\p{L}\p{N}]++[\r\n]*+|\s++$|\s*[\r\n]|\s+(?!\S)|\s",
        ),
        "o200k_base" => Some(tiktoken_rs::O200K_BASE_PAT_STR),
        _ => None,
    }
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

fn uses_byte_level(decoder: &Decoder) -> bool {
    match decoder {
        Decoder::ByteLevel(_) => true,
        Decoder::Sequence(seq) => seq.iter().any(uses_byte_level),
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

pub(crate) use stopdividingbyfour_tokenizers::hf::family;

pub(crate) fn raw_tokenizer(name: &str, data: &[u8]) -> Result<tokenizers::Tokenizer> {
    tokenizers::from_bytes(data).map_err(|source| {
        EligibilityError::InvalidTokenizerFile {
            name: name.into(),
            source,
        }
        .into()
    })
}

// tokenizers 1.0 returns IDs only. The boundary labeler also needs source byte ranges.
fn offset_tokenizer(name: &str, data: &[u8]) -> Result<tokenizers_offsets::Tokenizer> {
    let mut tokenizer = tokenizers_offsets::Tokenizer::from_bytes(data).map_err(|source| {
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

fn load_labeler(entry: &Entry, cache: &Path) -> Result<Box<dyn TokenLabeler>> {
    let name = entry.id().as_str().to_owned();
    match &entry.source {
        Source::RawTextCounts { .. } | Source::SingleUserCounts { .. } => {
            Err(EligibilityError::NoTokenBoundaries { name }.into())
        }
        Source::SentencePiece { url, sha256 } => {
            let bytes = fetch(cache, url, sha256)?;
            Ok(Box::new(
                sentencepiece::SentencePieceProcessor::from_serialized_proto(&bytes)?,
            ))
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
            Ok(Box::new(TiktokenLabeler {
                encoding: encoding.to_owned(),
                bpe: Box::new(bpe),
                pieces,
            }))
        }
        Source::HuggingFace {
            repo,
            revision,
            file,
            sha256,
        } => {
            let url = format!("https://huggingface.co/{repo}/resolve/{revision}/{file}");
            let data = fetch(cache, &url, sha256)?;
            if stopdividingbyfour_registry::sources::tekken_json(file) {
                return Ok(Box::new(stopdividingbyfour_tokenizers::tekken(&data)?));
            }
            json_labeler(entry, &data)
        }
        Source::TokenizerJson { url, sha256 } => json_labeler(entry, &fetch(cache, url, sha256)?),
    }
}

fn json_labeler(entry: &Entry, data: &[u8]) -> Result<Box<dyn TokenLabeler>> {
    let name = entry.id().to_string();
    let tokenizer = raw_tokenizer(&name, data)?;
    let actual = family(&tokenizer);
    if actual != entry.family {
        return Err(EligibilityError::FamilyMismatch {
            name,
            declared: entry.family,
            actual,
        }
        .into());
    }
    match actual {
        TokenizerFamily::Bpe if tokenizer.get_decoder().is_some_and(uses_byte_level) => {}
        // Gemma's BPE uses whitespace markers and byte fallback. Like WordPiece
        // and Unigram, its vocabulary pieces need source offsets for boundaries.
        TokenizerFamily::Bpe | TokenizerFamily::WordPiece | TokenizerFamily::Unigram => {
            return Ok(Box::new(OffsetLabeler(offset_tokenizer(&name, data)?)));
        }
        family => return Err(EligibilityError::UnsupportedFamily { name, family }.into()),
    }
    let decoder = byte_decoder();
    let mut pieces = vec![None; tokenizer.get_vocab_size(true)];
    for (token, id) in tokenizer.get_vocab(true) {
        if id as usize >= pieces.len() {
            pieces.resize(id as usize + 1, None);
        }
        // Added tokens written as plain text have no byte form; they are never
        // emitted while special tokens are encoded as text.
        pieces[id as usize] = token.chars().map(|c| decoder.get(&c).copied()).collect();
    }
    Ok(Box::new(HuggingFaceByteLabeler { tokenizer, pieces }))
}

fn verify_pieces<B: AsRef<[u8]>>(
    id: TokenizerId<'_>,
    text: &str,
    ids: &[u32],
    piece_of: impl Fn(u32) -> Option<B>,
    mut starts: Option<&mut [u8]>,
) -> Result<usize> {
    let name = || id.as_str().to_owned();
    let raw = text.as_bytes();
    let mut pos = 0;
    let preview: String = text.chars().take(40).collect();
    for &token in ids {
        let piece = piece_of(token).ok_or_else(|| EligibilityError::NoByteForm {
            name: name(),
            id: token,
            preview: preview.clone(),
        })?;
        let piece = piece.as_ref();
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
        if let Some(starts) = starts.as_deref_mut() {
            starts[pos] = 1;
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

impl TokenLabeler for stopdividingbyfour_tokenizers::Tekken {
    fn label(&self, id: TokenizerId<'_>, text: &str, starts: Option<&mut [u8]>) -> Result<usize> {
        let ids = self.encode_ordinary(text);
        verify_pieces(id, text, &ids, |token| self.token_bytes(token), starts)
    }
}

impl TokenLabeler for sentencepiece::SentencePieceProcessor {
    fn label(
        &self,
        id: TokenizerId<'_>,
        text: &str,
        mut starts: Option<&mut [u8]>,
    ) -> Result<usize> {
        let pieces = self.encode(text)?;
        for piece in &pieces {
            let (start, end) = (piece.span.0 as usize, piece.span.1 as usize);
            // A dummy prefix or byte fallback can produce zero-width spans.
            if start > end || end > text.len() {
                return Err(EligibilityError::InvalidOffsets {
                    name: id.to_string(),
                    start,
                    end,
                }
                .into());
            }
            if let Some(starts) = starts.as_deref_mut() {
                if start < starts.len() {
                    starts[start] = 1;
                }
            }
        }
        Ok(pieces.len())
    }
}

impl RawCounter for OffsetLabeler {
    fn count(&self, text: &str) -> Result<usize> {
        Ok(self.0.encode(text, false).map_err(Error::Tokenizer)?.len())
    }
}

impl TokenLabeler for OffsetLabeler {
    fn label(
        &self,
        id: TokenizerId<'_>,
        text: &str,
        mut starts: Option<&mut [u8]>,
    ) -> Result<usize> {
        let raw = text.as_bytes();
        let encoding = self.0.encode(text, false).map_err(Error::Tokenizer)?;
        for &(start, end) in encoding.get_offsets() {
            if start >= end || end > raw.len() {
                return Err(EligibilityError::InvalidOffsets {
                    name: id.as_str().to_owned(),
                    start,
                    end,
                }
                .into());
            }
            // Normalization can map several tokens to the same original byte.
            // The context target is binary; the regression target retains the full count.
            if let Some(starts) = starts.as_deref_mut() {
                starts[start] = 1;
            }
        }
        Ok(encoding.len())
    }

    #[cfg(test)]
    fn can_ignore_blank(&self) -> bool {
        true
    }
}

impl RawCounter for TiktokenLabeler {
    fn count(&self, text: &str) -> Result<usize> {
        Ok(self.bpe.encode_ordinary(text).len())
    }
}

impl TokenLabeler for TiktokenLabeler {
    fn label(&self, id: TokenizerId<'_>, text: &str, starts: Option<&mut [u8]>) -> Result<usize> {
        let ids = self.bpe.encode_ordinary(text);
        verify_pieces(
            id,
            text,
            &ids,
            |tok| self.pieces.get(tok as usize).map(Vec::as_slice),
            starts,
        )
    }

    /// For tiktoken encodings, tiktoken-rs ships its own copy; both must count alike.
    fn verify_corpus(&self, texts: &mut dyn Iterator<Item = &str>) -> Result<()> {
        let reference = tiktoken(&self.encoding).ok_or_else(|| Error::TiktokenReferenceLoad {
            encoding: self.encoding.clone(),
            message: "unsupported encoding".into(),
        })?;
        for text in texts {
            if self.bpe.encode_ordinary(text) != reference.encode_ordinary(text) {
                return Err(Error::TiktokenReferenceMismatch {
                    encoding: self.encoding.clone(),
                    preview: text.chars().take(40).collect(),
                });
            }
        }
        Ok(())
    }
}

impl RawCounter for HuggingFaceByteLabeler {
    fn count(&self, text: &str) -> Result<usize> {
        count_raw(&self.tokenizer, text).map_err(Error::Tokenizer)
    }
}

impl TokenLabeler for HuggingFaceByteLabeler {
    fn label(&self, id: TokenizerId<'_>, text: &str, starts: Option<&mut [u8]>) -> Result<usize> {
        let encodings = self
            .tokenizer
            .encode(text, &raw_options())
            .wait()
            .map_err(Error::Tokenizer)?;
        verify_pieces(
            id,
            text,
            encodings[0].ids(),
            |tok| self.pieces.get(tok as usize)?.as_deref(),
            starts,
        )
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
fn digit_rule(labeler: &dyn RawCounter) -> u8 {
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
            .all(|s| labeler.count(s).unwrap() == s.len().div_ceil(g))
        {
            return g as u8;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use stopdividingbyfour_registry::Registry;

    use super::*;

    fn test_labeler(family: &str, data: &str) -> Result<Box<dyn TokenLabeler>> {
        let dir = tempfile::tempdir().unwrap();
        let pin = crate::dataset::sha256_hex(data.as_bytes());
        std::fs::write(dir.path().join(&pin), data).unwrap();
        let path = dir.path().join("test");
        std::fs::create_dir(&path).unwrap();
        let manifest = format!("family = {family:?}\n[source]\ntype = \"huggingface\"\nrepo = \"test/model\"\nrevision = \"test\"\nfile = \"tokenizer.json\"\nsha256 = {pin:?}");
        std::fs::write(path.join(stopdividingbyfour_registry::MANIFEST), manifest).unwrap();
        let registry = Registry::read(dir.path()).unwrap();
        load_labeler(registry.get("test").unwrap(), dir.path())
    }

    #[test]
    fn bpe_byte_fallback_uses_source_offsets() {
        let vocab: BTreeMap<_, _> = (0..=u8::MAX)
            .map(|byte| (format!("<0x{byte:02X}>"), byte))
            .collect();
        let data = serde_json::json!({
            "version": "1.0",
            "decoder": {"type": "ByteFallback"},
            "model": {
                "type": "BPE", "byte_fallback": true, "merges": [], "vocab": vocab
            }
        });
        let labeler = test_labeler("bpe", &data.to_string()).unwrap();
        let mut starts = [0; 3];
        let id = TokenizerId::new("test").unwrap();
        assert_eq!(labeler.label(id, "éx", Some(&mut starts)).unwrap(), 3);
        assert_eq!(starts, [1, 0, 1]);
    }

    #[rstest]
    #[case::bpe("bpe", "tokenizer file contains wordpiece")]
    #[case::unigram("unigram", "tokenizer file contains wordpiece")]
    fn validates_the_algorithm_even_with_a_byte_level_decoder(
        #[case] family: &str,
        #[case] reason: &str,
    ) {
        let data = r###"{
            "version": "1.0",
            "decoder": {"type": "ByteLevel"},
            "model": {
                "type": "WordPiece", "unk_token": "[UNK]", "continuing_subword_prefix": "##",
                "max_input_chars_per_word": 100, "vocab": {"[UNK]": 0, "hello": 1}
            }
        }"###;
        let err = test_labeler(family, data)
            .err()
            .expect("BPE labeler must reject this file");
        assert!(
            matches!(
                err,
                Error::Eligibility(EligibilityError::FamilyMismatch { .. })
            ),
            "{err}"
        );
        assert!(err.to_string().contains(reason), "{err}");
    }

    #[test]
    fn tiktoken_cross_check_requires_a_reference_encoding() {
        let labeler = TiktokenLabeler {
            encoding: "unknown".into(),
            bpe: Box::new(CoreBPE::new(HashMap::default(), HashMap::default(), ".").unwrap()),
            pieces: Vec::new(),
        };
        assert!(matches!(
            labeler.verify_corpus(&mut std::iter::empty()),
            Err(Error::TiktokenReferenceLoad { encoding, .. }) if encoding == "unknown"
        ));
    }

    #[rstest]
    #[case::missing_rank(b"not-a-valid-line")]
    #[case::invalid_base64(b"!!! 0")]
    #[case::invalid_rank(b"YQ== notanumber")]
    fn corrupt_tiktoken_rank_file_returns_operational_error(#[case] input: &[u8]) {
        let err = parse_tiktoken_ranks::<std::hash::RandomState>("cl100k_base", input).unwrap_err();
        assert!(matches!(err, Error::TiktokenRankFile { .. }), "{err}");
    }
}
