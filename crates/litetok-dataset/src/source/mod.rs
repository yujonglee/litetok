//! Transports that supply a snapshot's directory of JSONL files.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

use tempfile::TempDir;

use crate::Result;

mod local;
mod s3;

pub use local::LocalDir;
pub use s3::S3Prefix;

/// A snapshot directory on disk. A downloaded one is removed on drop.
pub struct Fetched {
    dir: PathBuf,
    _temp: Option<TempDir>,
}

impl Fetched {
    pub fn path(&self) -> &Path {
        &self.dir
    }
}

pub trait Source {
    fn fetch(&self) -> Result<Fetched>;
}

/// `s3://bucket/prefix` selects S3; anything else is a local directory.
pub fn parse(location: &OsStr) -> Result<Box<dyn Source>> {
    match location.to_str().and_then(|s| s.strip_prefix("s3://")) {
        Some(uri) => Ok(Box::new(S3Prefix::new(uri)?)),
        None => Ok(Box::new(LocalDir::new(location))),
    }
}
