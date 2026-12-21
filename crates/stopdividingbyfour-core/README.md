# stopdividingbyfour-core

Feature extraction and scoring for [stopdividingbyfour](https://crates.io/crates/stopdividingbyfour) token count estimates: one scan of the text computes the features, and a tokenizer's weights turn them into a count. The `stopdividingbyfour` runtime and its trainer share this crate so both score text identically.

Depend on `stopdividingbyfour` instead of this crate. Its features select what this crate compiles, and it pins the matching version.
