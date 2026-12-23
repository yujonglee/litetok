//! Every tokenizer reproduces the estimates training recorded for the fixed texts in
//! `tests/golden.toml`. Deliberate changes to inference semantics require a new
//! `LinearV1Weights::CONTRACT` ID, SDK support and retraining.

#![cfg(feature = "estimate")]

use std::path::Path;

use rstest::{fixture, rstest};
use stopdividingbyfour_runtime::{request_estimators, request_model, TextTokenizer};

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

struct GoldenFixture {
    hash: String,
    texts: Vec<String>,
    model_dir: &'static Path,
    registry: stopdividingbyfour_registry::Registry,
}

#[fixture]
fn golden_fixture() -> GoldenFixture {
    let (bytes, texts) = read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden.toml"));
    let hash = format!("{:016x}", fnv1a(&bytes));
    let texts: Vec<String> = texts["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let model_dir = Path::new(env!("STOPDIVIDINGBYFOUR_RESOLVED_REGISTRY_DIR"));
    let registry = stopdividingbyfour_registry::Registry::read(model_dir).unwrap();
    GoldenFixture {
        hash,
        texts,
        model_dir,
        registry,
    }
}

#[cfg(all(feature = "snapshot", feature = "all-tokenizers"))]
#[rstest]
fn portable_fits_preserve_scores_and_counts(golden_fixture: GoldenFixture) {
    use stopdividingbyfour_runtime::{snapshot::BoundSnapshot, AudioCounter, ImageCounter};
    let snapshot =
        BoundSnapshot::from_json(include_str!(concat!(env!("OUT_DIR"), "/snapshot.json"))).unwrap();
    let mut checked = std::collections::BTreeSet::new();
    for id in snapshot.ids() {
        let model = snapshot.model(id).unwrap();
        assert_eq!(
            model.image_formula(),
            ImageCounter::from_model(id).ok().map(ImageCounter::formula),
            "image formula for {id}"
        );
        assert_eq!(
            model.audio_formula(),
            AudioCounter::from_model(id).ok().map(AudioCounter::formula),
            "audio formula for {id}"
        );
        let bundled = stopdividingbyfour_runtime::Model::from_id(id);
        if let Some(raw) = model.raw_spec() {
            let reference = bundled.unwrap();
            let expected = reference.raw_spec().unwrap();
            assert_eq!(raw.id, expected.id, "{id}");
            if checked.insert(raw.id.to_string()) {
                for text in &golden_fixture.texts {
                    let bytes = text.as_bytes();
                    assert_eq!(
                        raw.raw(bytes).to_bits(),
                        expected.raw(bytes).to_bits(),
                        "{id}"
                    );
                    assert_eq!(
                        raw.estimate_bytes(bytes),
                        expected.estimate_bytes(bytes),
                        "{id}"
                    );
                }
            }
        } else if let Some(request) = model.request_model() {
            let expected = request_model(request.estimator.id.as_str())
                .unwrap()
                .estimator;
            if checked.insert(request.estimator.id.to_string()) {
                for text in golden_fixture.texts.iter().filter(|s| !s.is_empty()) {
                    assert_eq!(
                        request.estimator.raw(text).to_bits(),
                        expected.raw(text).to_bits()
                    );
                    assert_eq!(request.estimator.estimate(text), expected.estimate(text));
                }
            }
        }
    }
    assert_eq!(
        checked.len(),
        request_estimators().len()
            + TextTokenizer::all()
                .map(|t| t.estimator())
                .collect::<std::collections::BTreeSet<_>>()
                .len()
    );
}

#[rstest]
fn golden_request_estimators(golden_fixture: GoldenFixture) {
    if let Some(entry) = golden_fixture.registry.get("claude-4.7-5.x") {
        let enabled = cfg!(any(feature = "all-tokenizers", feature = "claude-4.7-5.x"));
        assert_eq!(request_model("claude-sonnet-5-5").is_some(), enabled);
        assert_eq!(entry.request_model().unwrap().as_str(), "claude-sonnet-5-5");
    }
    for estimator in request_estimators() {
        let name = estimator.id.as_str();
        assert!(TextTokenizer::from_name(name).is_err());
        assert_eq!(estimator.estimate(""), None);
        let entry = golden_fixture.registry.get(name).unwrap();
        assert_eq!(entry.request_model(), Some(estimator.id));
        let (_, golden) = read(&entry.generated_dir().join("golden.toml"));
        assert_eq!(golden["texts"].as_str(), Some(golden_fixture.hash.as_str()));
        let inputs = golden_fixture
            .texts
            .iter()
            .map(String::as_str)
            .filter(|text| !text.is_empty());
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
}

#[rstest]
fn golden_tokenizers(golden_fixture: GoldenFixture) {
    for tokenizer in TextTokenizer::all() {
        let path = golden_fixture
            .model_dir
            .join(tokenizer.estimator().as_str())
            .join("generated/golden.toml");
        let (_, golden) = read(&path);
        assert_eq!(
            golden["texts"].as_str(),
            Some(golden_fixture.hash.as_str()),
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
            "{}: output differs from training. For deliberate semantic changes, introduce a new \
             LinearV1Weights::CONTRACT ID, add SDK support and retrain with \
             `cargo run -p stopdividingbyfour-train -- tokenizer --all`",
            tokenizer.name()
        );
        let actual: Vec<i64> = golden_fixture
            .texts
            .iter()
            .map(|t| tokenizer.count_estimate(t.as_str()) as i64)
            .collect();
        assert_eq!(actual, expected, "{message}");
        // Bit-exact, so changes too small to move a rounded estimate still fail.
        let actual_raw: Vec<u64> = golden_fixture
            .texts
            .iter()
            .map(|t| tokenizer.raw(t.as_bytes()).to_bits())
            .collect();
        let raw: Vec<u64> = raw.iter().map(|r| r.to_bits()).collect();
        assert_eq!(actual_raw, raw, "{message}");
    }
}

#[cfg(all(feature = "snapshot", feature = "all-tokenizers", feature = "exact"))]
#[test]
fn every_built_in_rule_has_a_working_exact_encoder() {
    use stopdividingbyfour_registry::snapshot::Snapshot;
    use stopdividingbyfour_runtime::snapshot::{BoundSnapshot, Exact};
    use stopdividingbyfour_runtime::Model;

    let json = include_str!(concat!(env!("OUT_DIR"), "/snapshot.json"));
    let snapshot = BoundSnapshot::from_json(json).unwrap();
    for rule in Snapshot::decode(json).unwrap().models {
        if !matches!(rule.exact, Exact::BuiltIn { .. }) {
            continue;
        }
        let mut id = rule.id;
        if rule.prefix {
            id.push_str("probe");
        }
        let model = snapshot.model(&id).unwrap();
        assert_eq!(model.exact_selection(), Some(&rule.exact), "{id}");
        let count = model
            .count_exact("x")
            .unwrap_or_else(|err| panic!("{id}: {err}"));
        assert_eq!(count.text, 1, "{id}");
        assert_eq!(
            Model::from_id(&id).unwrap().count_exact("x").unwrap().text,
            count.text,
            "{id}"
        );
    }
}

#[cfg(all(feature = "snapshot", feature = "all-tokenizers", feature = "exact"))]
#[test]
fn checkpoint_selection_cannot_inherit_the_estimators_encoder() {
    use stopdividingbyfour_runtime::snapshot::{BoundSnapshot, Exact};
    let snapshot =
        BoundSnapshot::from_json(include_str!(concat!(env!("OUT_DIR"), "/snapshot.json"))).unwrap();
    let builtin = snapshot.model("gpt-4o").unwrap();
    let checkpoint = snapshot.model("openai/gpt-oss-20b").unwrap();
    assert_eq!(
        builtin.raw_spec().unwrap().id,
        checkpoint.raw_spec().unwrap().id
    );
    assert!(matches!(
        checkpoint.exact_selection(),
        Some(Exact::Checkpoint { .. })
    ));
    assert!(checkpoint.count_estimate("Hello").is_ok());
    assert!(checkpoint.count_exact("Hello").is_err());
    assert_eq!(builtin.count_exact("Hello").unwrap().text, 1);
}
