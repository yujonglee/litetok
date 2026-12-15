# litetok-runtime

The runtime behind [litetok](https://crates.io/crates/litetok): the estimator, exact encoding and the embedded model data. Its build script generates the tokenizer table from `litetok-registry`.

Depend on `litetok` instead of this crate. Its features select what this crate compiles, and it pins the matching version.
