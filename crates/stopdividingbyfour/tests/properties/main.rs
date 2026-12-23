//! Run as a normal Rust test or replay each case through the built SDKs with
//! `mise exec -- pnpm nx run @stopdividingbyfour/workspace:properties`.
//! Set SDK_TEST_SEED and SDK_TEST_CASES to reproduce a nightly run.
#![cfg(all(feature = "providers", feature = "all-tokenizers"))]

mod bindings;
mod requests;

use proptest::{
    prelude::*,
    test_runner::{Config, RngSeed, TestCaseResult, TestRunner},
};
use serde_json::{json, Value};
use stopdividingbyfour::{
    estimate_text, AudioInput, ImageDetail, ImageInput, Model, TextTokenizer, VideoInput,
};

fn text() -> impl Strategy<Value = String> {
    let pieces = vec![
        "a", "7", " ", "\n", "\0", "\"\\", "é", "e\u{301}", "한", "東京", "🐾",
    ];
    let piece = prop_oneof![
        3 => prop::sample::select(pieces).prop_map(str::to_owned),
        1 => any::<char>().prop_map(|c| c.to_string()),
    ];
    let width = prop::sample::select(vec![
        1, 2, 7, 15, 16, 17, 23, 24, 25, 31, 32, 33, 63, 64, 65,
    ]);
    prop::collection::vec((piece, width), 0..5)
        .prop_map(|runs| runs.into_iter().map(|(s, n)| s.repeat(n)).collect())
}

fn text_cases(
    first: &str,
    suffix: &str,
    check: &impl Fn(Value) -> TestCaseResult,
) -> TestCaseResult {
    let full = format!("{first}{suffix}");
    for tokenizer in TextTokenizer::all() {
        let count = tokenizer.count_estimate(&full);
        let before = tokenizer.count_estimate(first);
        assert_eq!(count, tokenizer.count_estimate_bytes(full.as_bytes()));
        assert_eq!(count == 0, full.is_empty());
        let mut prefix = tokenizer.prefix();
        prefix.append(first);
        let mut fork = prefix.clone();
        fork.append(suffix);
        assert_eq!(fork.estimate(), count);
        assert_eq!(prefix.estimate(), before);
        #[cfg(feature = "exact")]
        if tokenizer.supports_exact() {
            assert_eq!(
                tokenizer.count_exact(&full).unwrap(),
                tokenizer.encode(&full).unwrap().len()
            );
        }
        check(json!({
            "api": "prefix", "name": tokenizer.name(), "first": first,
            "suffix": suffix, "before": before, "count": count
        }))?;
    }

    for model in [
        "gpt-4o",
        "mistral-large-4",
        "claude-sonnet-5-5",
        "gemini-2.5-pro",
        "unknown-model",
    ] {
        let result = estimate_text(model, &full).unwrap();
        assert_eq!(result, estimate_text(model, full.as_bytes()).unwrap());
        let (tokenizer, fallback) = stopdividingbyfour::text_estimator(model).unwrap();
        assert_eq!(result.count, tokenizer.count_estimate(&full));
        assert_eq!(result.fallback, fallback);
        check(json!({
            "api": "text", "model": model, "text": full,
            "estimate": {
                "count": result.count, "estimator": result.estimator,
                "fallback": result.fallback.map(|reason| reason.as_str())
            }
        }))?;
    }
    Ok(())
}

fn media_cases(
    (width, height, duration): (u32, u32, u64),
    check: &impl Fn(Value) -> TestCaseResult,
) -> TestCaseResult {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend(width.to_be_bytes());
    png.extend(height.to_be_bytes());
    for id in ["gpt-4o", "gpt-5.4"] {
        let model = Model::from_id(id).unwrap();
        for detail in [ImageDetail::High, ImageDetail::Low, ImageDetail::Auto] {
            let input = ImageInput::new(width, height).unwrap().with_detail(detail);
            let count = model.count_image(input).unwrap();
            assert_eq!(
                model.image().unwrap().count_bytes(&png, detail).unwrap(),
                count
            );
            check(json!({
                "api": "image", "model": id, "png": png, "width": width, "height": height,
                "detail": detail.as_str(), "count": count
            }))?;
        }
    }
    let id = "gemini-2.5-flash";
    let model = Model::from_id(id).unwrap();
    let audio = model.count_audio(AudioInput::from_ms(duration)).unwrap();
    let clip = VideoInput::from_ms(duration);
    let video = model.count_video(clip).unwrap();
    let silent = model.count_video(clip.with_audio(false)).unwrap();
    assert_eq!(video, silent + audio);
    check(json!({
        "api": "media", "model": id, "duration": duration,
        "audio": audio, "video": video, "silent": silent
    }))
}

fn exercise(check: impl Fn(Value) -> TestCaseResult) {
    let seed = std::env::var("SDK_TEST_SEED").map_or(42, |s| s.parse().unwrap());
    let cases = std::env::var("SDK_TEST_CASES").map_or(24, |s| s.parse().unwrap());
    assert!(cases > 0);
    let mut runner = TestRunner::new(Config {
        cases,
        rng_seed: RngSeed::Fixed(seed),
        failure_persistence: None,
        ..Config::default()
    });
    let media = (1..4097u32, 1..4097u32, 0..120001u64);
    let scenario = (
        text(),
        text(),
        prop::collection::vec((text(), text()), 0..3),
        any::<bool>(),
        any::<bool>(),
        0..3u8,
        0..3u8,
        media,
    );
    let result = runner.run(
        &scenario,
        |(first, suffix, turns, blocks, call, choice, mutation, dimensions)| {
            text_cases(&first, &suffix, &check)?;
            media_cases(dimensions, &check)?;
            let prompt = requests::Prompt {
                first,
                suffix,
                turns,
                blocks,
                call,
                choice,
            };
            prompt.check(mutation, &check)
        },
    );
    if let Err(error) = result {
        panic!("SDK_TEST_SEED={seed} SDK_TEST_CASES={cases}\n{error}");
    }
}

#[test]
fn public_api() {
    exercise(|_| Ok(()));
}
