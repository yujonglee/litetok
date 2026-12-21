# stopdividingbyfour-runtime

The runtime behind [stopdividingbyfour](https://crates.io/crates/stopdividingbyfour): the estimator, exact encoding and the embedded model data. Its build script generates the tokenizer table from `stopdividingbyfour-registry`.

Depend on `stopdividingbyfour` instead of this crate. Its features select what this crate compiles, and it pins the matching version.
