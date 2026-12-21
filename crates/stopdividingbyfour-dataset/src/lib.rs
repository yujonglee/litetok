//! Pinned text datasets: a snapshot is a directory of JSONL files of documents, each assigned to
//! one split and holding text samples. Reading verifies the snapshot's SHA-256, rejects duplicate
//! documents and samples, and assigns every document a fold within its split and domain. How the
//! documents are divided into files is free: it changes neither their order nor the digest.
//!
//! One line per document:
//!
//! ```json
//! {"source": "doc-id", "domain": "code", "split": "train", "samples": [["kind", "text"]]}
//! ```

mod dataset;
mod error;
mod snapshot;
pub mod source;

pub use dataset::{fold_of, sha256_hex, Dataset, Layout, Row};
pub use error::{Error, Location, Result};
pub use source::Source;
