//! A snapshot directory on the local filesystem.

use std::path::PathBuf;

use super::{Fetched, Source};
use crate::Result;

pub struct LocalDir(PathBuf);

impl LocalDir {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }
}

impl Source for LocalDir {
    fn fetch(&self) -> Result<Fetched> {
        Ok(Fetched {
            dir: self.0.clone(),
            _temp: None,
        })
    }
}
