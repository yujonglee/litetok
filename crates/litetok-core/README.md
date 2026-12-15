# litetok-core

Feature extraction and scoring for [litetok](https://crates.io/crates/litetok) token count estimates: one scan of the text computes the features, and a tokenizer's weights turn them into a count. The `litetok` runtime and its trainer share this crate so both score text identically.

Depend on `litetok` instead of this crate. Its features select what this crate compiles, and it pins the matching version.
