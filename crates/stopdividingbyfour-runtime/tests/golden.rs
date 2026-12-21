//! Every tokenizer reproduces the estimates training recorded for the fixed texts in
//! `tests/golden.toml`. A runtime change that alters any estimate fails here until the feature
//! version is bumped and the data retrained, so stale data cannot ship silently.

#![cfg(feature = "estimate")]

use std::path::Path;

use stopdividingbyfour_runtime::{request_estimator, request_estimators, Tokenizer};

/// FNV-1a, 64-bit. Training computes the same hash of tests/golden.toml.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ b as u64).wrapping_mul(0x100_0000_01b3)
    })
}

fn read(path: &Path) -> (Vec<u8>, toml::Table) {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let table = std::str::from_utf8(&bytes).unwrap().parse().unwrap();
    (bytes, table)
}

#[test]
fn golden() {
    let (bytes, texts) = read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden.toml"));
    let hash = format!("{:016x}", fnv1a(&bytes));
    let texts: Vec<&str> = texts["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let model = Path::new(env!("STOPDIVIDINGBYFOUR_RESOLVED_REGISTRY_DIR"));
    let registry = stopdividingbyfour_registry::Registry::read(model).unwrap();
    if let Some(entry) = registry.get("claude-4.7-5.x") {
        let enabled = cfg!(any(feature = "all-tokenizers", feature = "claude-4.7-5.x"));
        assert_eq!(request_estimator("claude-sonnet-5-5").is_some(), enabled);
        assert_eq!(entry.request_model().unwrap().as_str(), "claude-sonnet-5-5");
    }
    for estimator in request_estimators() {
        let name = estimator.id.as_str();
        assert!(Tokenizer::from_name(name).is_err());
        assert_eq!(request_estimator(name).unwrap().estimate(""), None);
        let entry = registry.get(name).unwrap();
        assert_eq!(entry.request_model(), Some(estimator.id));
        let (_, golden) = read(&entry.generated_dir().join("golden.toml"));
        assert_eq!(golden["texts"].as_str(), Some(hash.as_str()));
        let inputs = texts.iter().copied().filter(|text| !text.is_empty());
        let estimates: Vec<_> = inputs
            .clone()
            .map(|s| estimator.estimate(s).unwrap() as i64)
            .collect();
        let expected: Vec<_> = golden["estimates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_integer().unwrap())
            .collect();
        assert_eq!(estimates, expected, "{name}");
        let raw: Vec<_> = inputs.map(|s| estimator.raw(s).to_bits()).collect();
        let expected: Vec<_> = golden["raw"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_float().unwrap().to_bits())
            .collect();
        assert_eq!(raw, expected, "{name}");
    }
    for tokenizer in Tokenizer::all() {
        let path = model.join(tokenizer.name()).join("generated/golden.toml");
        let (_, golden) = read(&path);
        assert_eq!(
            golden["texts"].as_str(),
            Some(hash.as_str()),
            "{}: tests/golden.toml changed; retrain with `cargo run -p stopdividingbyfour-train -- tokenizer --all`",
            path.display()
        );
        let expected: Vec<i64> = golden["estimates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_integer().unwrap())
            .collect();
        let raw: Vec<f64> = golden["raw"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_float().unwrap())
            .collect();
        let message = format!(
            "{}: output differs from training. If the runtime changed on purpose, retrain with \
             `cargo run -p stopdividingbyfour-train -- tokenizer --all`",
            tokenizer.name()
        );
        let actual: Vec<i64> = texts
            .iter()
            .map(|t| tokenizer.count_estimate(t) as i64)
            .collect();
        assert_eq!(actual, expected, "{message}");
        // Bit-exact, so changes too small to move a rounded estimate still fail.
        let actual_raw: Vec<u64> = texts
            .iter()
            .map(|t| tokenizer.raw(t.as_bytes()).to_bits())
            .collect();
        let raw: Vec<u64> = raw.iter().map(|r| r.to_bits()).collect();
        assert_eq!(actual_raw, raw, "{message}");
    }
}
