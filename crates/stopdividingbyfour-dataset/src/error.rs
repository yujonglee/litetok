use std::fmt;
use std::io;
use std::path::PathBuf;
use std::process::ExitStatus;

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// A line of one snapshot file, such as `korean.jsonl:12`.
#[derive(Clone, Debug)]
pub struct Location {
    pub file: String,
    pub line: usize,
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.file, self.line)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("opening snapshot {}: {source}", path.display())]
    Open { path: PathBuf, source: io::Error },
    #[error("snapshot {} has no .jsonl files", .0.display())]
    NoFiles(PathBuf),
    #[error("expected an S3 prefix: s3://bucket/prefix, got {0:?}")]
    InvalidS3Uri(String),
    #[error("starting AWS CLI to fetch {uri}: {source}")]
    AwsCliStart { uri: String, source: io::Error },
    #[error("AWS CLI failed to fetch {uri} ({status})")]
    AwsCliFailed { uri: String, status: ExitStatus },
    /// The expected digest is not 64 hexadecimal digits.
    #[error("the expected SHA-256 must contain 64 hexadecimal digits")]
    InvalidPin,
    #[error("snapshot SHA-256 mismatch: expected {expected}, got {actual}")]
    Digest { expected: String, actual: String },
    #[error("reading {at}: {source}")]
    ReadLine { at: Location, source: io::Error },
    #[error("invalid document at {at}: {source}")]
    Json {
        at: Location,
        source: serde_json::Error,
    },
    #[error("unknown split {split:?} at {at}")]
    UnknownSplit { at: Location, split: String },
    #[error("duplicate document source at {at}")]
    DuplicateSource { at: Location },
    #[error("duplicate sample at {at}")]
    DuplicateSample { at: Location },
    #[error("split {0} has no samples")]
    EmptySplit(&'static str),
    #[error("group {group:?} has no samples in split {split}")]
    EmptyGroupSplit { group: String, split: &'static str },
}
