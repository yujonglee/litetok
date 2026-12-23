use std::io;
use std::path::PathBuf;

use stopdividingbyfour_registry::TokenizerFamily;

pub type Result<T, E = Error> = std::result::Result<T, E>;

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
    Toml(#[from] toml::ser::Error),

    // Inputs.
    #[error(
        "set STOPDIVIDINGBYFOUR_CORPUS to a directory of JSONL files or s3://bucket/prefix, or restore the corpus at {}",
        .0.display()
    )]
    MissingCorpus(PathBuf),
    #[error(
        "unknown model ID {0:?}: neither the catalog nor a public Hub repository with a \
        tokenizer.json has it"
    )]
    UnknownModel(String),

    // Tokenizer files.
    #[error("{repo}: {reason}")]
    Pin { repo: String, reason: String },
    #[error("{0} has no pinned file that the trainer can read")]
    NoTokenizerFile(String),
    #[error(transparent)]
    TokenizerFile(#[from] stopdividingbyfour_tokenizers::Error),
    #[error(transparent)]
    SentencePiece(#[from] sentencepiece::SentencePieceError),
    #[error("{name}: invalid tokenizer file: {source}")]
    InvalidTokenizerFile {
        name: String,
        source: tokenizers::Error,
    },
    #[error("{name}: catalog declares {declared}, tokenizer file contains {actual}")]
    FamilyMismatch {
        name: String,
        declared: TokenizerFamily,
        actual: TokenizerFamily,
    },
    #[error("unsupported tiktoken encoding {0}")]
    UnsupportedEncoding(String),
    #[error("{0}")]
    Tokenizer(tokenizers::Error),

    // Labels.
    #[error("{}: {source}", path.display())]
    CountFile { path: PathBuf, source: io::Error },
    #[error("{}: {source}", path.display())]
    LabelJson {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error(
        "{0}: the raw-text labels are missing or count other texts or another tokenizer; run the \
        train command"
    )]
    StaleLabels(String),
    #[error(
        "{0}: the hosted raw-text labels are missing or count other texts or another model; run \
        crates/stopdividingbyfour-train/scripts/collect_hosted.py {0}"
    )]
    UncollectedLabels(String),
    #[error("{0}: no family file declares a label_source for this label file")]
    UndeclaredLabels(String),
    #[error("{id}: invalid raw-text labels: {reason}")]
    InvalidLabels { id: String, reason: &'static str },
    #[error(
        "{id}: no count evidence that the pinned file {sha256} agrees with the labels; run the \
        train command"
    )]
    UnverifiedFile { id: String, sha256: String },
    #[error(
        "{id}: the pinned file {sha256} ({location}) disagrees with the labels; remove its pin, \
        then add it with OWNER/REPO=ID as a new tokenizer"
    )]
    OtherCounts {
        id: String,
        sha256: String,
        location: String,
    },

    // Request-count models.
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

    // Generated files.
    #[error("{}: {message}", path.display())]
    GoldenFile { path: PathBuf, message: String },
    #[error("{id}: {split} MAPE is {mape:.2}%, above the limit of {max}%")]
    Gate {
        id: String,
        split: &'static str,
        mape: f64,
        max: f64,
    },
    /// A missed gate of a tokenizer that is not in the repository yet.
    #[error("{gate}\nTo keep its labels without a fit, save this as {}:\n\n{file}", path.display())]
    NewGate {
        gate: Box<Self>,
        path: PathBuf,
        file: String,
    },
    #[error("{id}: [fits] shares the fit of {donor}, which costs more than the limits allow")]
    Share { id: String, donor: String },
    #[error("{id}: generated weights: {reason}")]
    Weights { id: String, reason: String },
    #[error("registry snapshot: {0}")]
    Snapshot(String),
    #[error("{}", .0.iter().map(Self::to_string).collect::<Vec<_>>().join("\n"))]
    Several(Vec<Self>),
}

/// Every value, or every error together.
pub fn all<T>(results: impl IntoIterator<Item = Result<T>>) -> Result<Vec<T>> {
    let (mut values, mut errors) = (Vec::new(), Vec::new());
    for result in results {
        match result {
            Ok(value) => values.push(value),
            Err(Error::Several(several)) => errors.extend(several),
            Err(error) => errors.push(error),
        }
    }
    if errors.is_empty() {
        Ok(values)
    } else {
        Err(Error::Several(errors))
    }
}
