use std::io;
use std::path::PathBuf;

use stopdividingbyfour_registry::TokenizerFamily;

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Tokenizer-eligibility rejections: non-fatal for the rest of a multi-tokenizer batch.
#[derive(Debug, thiserror::Error)]
pub enum EligibilityError {
    #[error("{name}: stored counts have no token boundaries")]
    NoTokenBoundaries { name: String },
    #[error("{name}: no split pattern for tiktoken encoding {encoding}")]
    NoSplitPattern { name: String, encoding: String },
    #[error("{name}: invalid tokenizer file: {source}")]
    InvalidTokenizerFile {
        name: String,
        source: tokenizers::Error,
    },
    #[error("{name}: registry declares {declared}, tokenizer file contains {actual}")]
    FamilyMismatch {
        name: String,
        declared: TokenizerFamily,
        actual: TokenizerFamily,
    },
    #[error("{name}: no trainer for tokenizer family {family}")]
    UnsupportedFamily {
        name: String,
        family: TokenizerFamily,
    },
    #[error("{name}: invalid source byte range {start}..{end}")]
    InvalidOffsets {
        name: String,
        start: usize,
        end: usize,
    },
    #[error("{name}: token {id} has no byte form in {preview:?}")]
    NoByteForm {
        name: String,
        id: u32,
        preview: String,
    },
    #[error("{name}: a token covers no bytes in {preview:?}")]
    EmptyToken { name: String, preview: String },
    #[error("{name}: tokens do not reproduce the input bytes of {preview:?}")]
    BytesMismatch { name: String, preview: String },
    #[error("{name}: tokens do not cover the input {preview:?}")]
    Uncovered { name: String, preview: String },
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Registry(#[from] stopdividingbyfour_registry::Error),
    #[error(transparent)]
    Dataset(#[from] stopdividingbyfour_dataset::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Env(#[from] envy::Error),
    #[error(transparent)]
    Eligibility(#[from] EligibilityError),

    #[error("source discovery: {0}")]
    Discovery(String),
    #[error("{0}: hosted raw counts need refreshing for this corpus or fixture set")]
    UnmeasuredCorpus(String),
    #[error(transparent)]
    Lock(#[from] toml::ser::Error),

    // Inputs.
    #[error(
        "set STOPDIVIDINGBYFOUR_CORPUS to a directory of JSONL files or s3://bucket/prefix, or restore the corpus at {}",
        .0.display()
    )]
    MissingCorpus(PathBuf),
    #[error("no registered tokenizers in family {0}")]
    EmptyFamily(TokenizerFamily),
    #[error(
        "add crates/stopdividingbyfour-registry/tokenizers/{0}/tokenizer.toml to register {0}"
    )]
    Unregistered(String),

    #[error("unknown model ID {0:?}")]
    UnknownModel(String),
    #[error("unknown catalog tokenizer ID {0:?}")]
    UnknownTokenizer(String),
    #[error("{0} has no verified raw-text label source")]
    NoLabelSource(String),
    #[error(transparent)]
    SentencePiece(#[from] sentencepiece::SentencePieceError),

    // Labeling operational / integrity failures (hard errors).
    #[error(transparent)]
    TokenizerFile(#[from] stopdividingbyfour_tokenizers::Error),
    #[error("{name}: invalid tiktoken rank file: {message}")]
    TiktokenRankFile { name: String, message: String },
    #[error("{encoding}: failed to load tiktoken-rs reference: {message}")]
    TiktokenReferenceLoad { encoding: String, message: String },
    #[error("{encoding}: pinned file and pattern disagree with tiktoken-rs on {preview:?}")]
    TiktokenReferenceMismatch { encoding: String, preview: String },
    #[error("{0}")]
    Tokenizer(tokenizers::Error),

    // Request-count models.
    #[error("{}: {source}", path.display())]
    RequestFile { path: PathBuf, source: io::Error },
    #[error("{id}: request count file does not match registry SHA-256")]
    RequestDigest { id: String },
    #[error("{id}: {source}")]
    RequestJson {
        id: String,
        source: serde_json::Error,
    },
    #[error("{id}: invalid single-user-message example in {split}")]
    InvalidRequestExample { id: String, split: &'static str },
    #[error("{id}: labels must match corpus texts and cover train, calibration and test")]
    RequestCoverage { id: String },

    // Installation.
    #[error("{}: {message}", path.display())]
    ModelFile { path: PathBuf, message: String },
    #[error("{}: {message}", path.display())]
    GoldenFile { path: PathBuf, message: String },
    #[error("cargo test -p stopdividingbyfour-runtime failed against the staged data; nothing installed")]
    StagedTestFailed,
    #[error("install failed: {0}")]
    Install(#[source] io::Error),
    #[error("kept the previous data (if any) for: {}", .0.join(", "))]
    Kept(Vec<String>),
}
