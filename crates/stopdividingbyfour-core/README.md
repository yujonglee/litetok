# stopdividingbyfour-core

The [stopdividingbyfour](https://crates.io/crates/stopdividingbyfour) runtime and trainer share text feature extraction and scoring. One scan computes the features, and a tokenizer's weights turn them into a count. The runtime also uses this crate's analytical image, audio and video token counters. The optional `sniff` feature reads image dimensions and audio durations.

Depend on `stopdividingbyfour` instead of this crate. Its features select what this crate compiles, and it pins the matching version.
