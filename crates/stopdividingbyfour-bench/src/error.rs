use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Args(#[from] pico_args::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[cfg(feature = "stopdividingbyfour")]
    #[error(transparent)]
    StopDividingByFour(#[from] stopdividingbyfour::Error),
    /// A third-party engine failed to load or count.
    #[error("{0}")]
    Engine(Box<dyn std::error::Error + Send + Sync>),
    #[error("supply --model PATH to a local tokenizer.json")]
    MissingModel,
    #[error("supply --tokenizer NAME to label the model file")]
    MissingTokenizerLabel,
    #[error("unexpected arguments {0:?}")]
    UnexpectedArgs(Vec<OsString>),
    #[error("--bytes, --requests and --rounds must be positive")]
    NotPositive,
    #[error("request count too large")]
    TooManyRequests,
    #[error("unknown case {0}")]
    UnknownCase(String),
    #[error("{} needs {needed} usable lines, found {found}", path.display())]
    ShortInput {
        path: PathBuf,
        needed: usize,
        found: usize,
    },
    #[error("unknown engine {0}")]
    UnknownEngine(String),
    #[error("--engine {0} does not use --model")]
    ModelUnused(String),
    #[error("unsupported tiktoken encoding {0}")]
    UnsupportedTiktoken(String),
}

impl Error {
    /// Wraps an error from a third-party engine.
    pub fn engine(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        Self::Engine(error.into())
    }
}
