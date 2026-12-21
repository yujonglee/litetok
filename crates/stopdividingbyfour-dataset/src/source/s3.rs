//! A snapshot synced from an S3 prefix through the AWS CLI.

use std::process::{Command, Stdio};

use super::{Fetched, Source};
use crate::{Error, Result};

pub struct S3Prefix(String);

impl S3Prefix {
    /// Takes `bucket/prefix`, with or without the `s3://` scheme.
    pub fn new(uri: &str) -> Result<Self> {
        let original = uri;
        let uri = uri
            .strip_prefix("s3://")
            .unwrap_or(uri)
            .trim_end_matches('/');
        let prefix = uri
            .split_once('/')
            .is_some_and(|(bucket, prefix)| !bucket.is_empty() && !prefix.is_empty());
        if !prefix {
            return Err(Error::InvalidS3Uri(original.to_owned()));
        }
        Ok(Self(format!("s3://{uri}/")))
    }
}

impl Source for S3Prefix {
    fn fetch(&self) -> Result<Fetched> {
        // The AWS CLI uses the job's normal credential chain. A failed transfer never
        // becomes a partial input, and the temporary directory is removed on drop.
        let temp = tempfile::tempdir()?;
        let status = Command::new("aws")
            .args(["s3", "sync", "--only-show-errors"])
            .args(["--exclude", "*", "--include", "*.jsonl", &self.0])
            .arg(temp.path())
            .stdin(Stdio::null())
            .status()
            .map_err(|source| Error::AwsCliStart {
                uri: self.0.clone(),
                source,
            })?;
        if !status.success() {
            return Err(Error::AwsCliFailed {
                uri: self.0.clone(),
                status,
            });
        }
        Ok(Fetched {
            dir: temp.path().to_owned(),
            _temp: Some(temp),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::S3Prefix;

    #[test]
    fn requires_a_prefix() {
        assert!(S3Prefix::new("s3://bucket/corpus").is_ok());
        assert!(S3Prefix::new("bucket/snapshots/v1/").is_ok());
        for bad in ["s3://bucket", "s3://bucket/", "s3:///corpus"] {
            assert!(S3Prefix::new(bad).is_err(), "{bad}");
        }
    }
}
