use stopdividingbyfour_runtime::{
    Error, Modality, Model, ModelSpec, VideoCounter, VideoInput, VideoResolution,
};

#[test]
fn static_frame_budgets_include_one_timestamp_and_optional_audio() {
    use VideoResolution::*;
    for (model, budgets, audio) in [
        ("gemini-2.5-flash", [258, 66, 258, 258], 32),
        ("gemini-3.1-pro-preview", [70, 70, 70, 280], 25),
        ("gemini-4-carbon", [70, 70, 70, 280], 25),
    ] {
        let counter = VideoCounter::from_model(model).unwrap();
        assert_eq!(counter, VideoCounter::from_name(counter.name()).unwrap());
        assert_eq!(counter.count_ms(0), 0);
        assert_eq!(counter.count_ms(1000), budgets[0] + 5 + audio);
        for (resolution, budget) in [Default, Low, Medium, High].into_iter().zip(budgets) {
            let clip = VideoInput::from_ms(1500).with_resolution(resolution);
            assert_eq!(counter.count(clip.with_audio(false)), 2 * (budget + 5));
            assert_eq!(
                counter.count(clip.with_fps(0.5).unwrap()),
                budget + 5 + (audio * 3).div_ceil(2)
            );
            assert_eq!(
                counter.count(clip.with_fps(2.0).unwrap()),
                3 * (budget + 5) + (audio * 3).div_ceil(2)
            );
        }
    }
}

#[test]
fn sample_boundaries_and_saturation() {
    let counter = VideoCounter::from_model("gemini-3.5-flash").unwrap();
    let clip = VideoInput::from_ms(1);
    for fps in [0.0, -1.0, 0.0001, 0.0091, 24.001, f64::NAN, f64::INFINITY] {
        assert!(clip.with_fps(fps).is_none());
    }
    for milli_fps in 1..=24_000 {
        let rate = f64::from(milli_fps);
        let expected = clip.with_fps(rate / 1000.0).unwrap();
        assert_eq!(clip.with_fps(rate * 0.001), Some(expected));
    }
    assert_eq!(counter.count(clip.with_fps(0.001).unwrap()), 76);
    let large = VideoInput::from_secs(u64::MAX).with_fps(24.0).unwrap();
    assert_eq!(counter.count(large), usize::MAX);
}

#[test]
fn video_resolution_is_independent_and_opt_in() {
    let counter = VideoCounter::from_model("gemini-2.5-pro").unwrap();
    let model = Model::from_spec("alias", &ModelSpec::default().with_video(counter.id())).unwrap();
    assert!(model.supports(Modality::Video));
    assert!(!model.supports(Modality::Audio));
    assert_eq!(model.video(), Some(counter));
    assert_eq!(model.count_video(VideoInput::from_secs(1)).unwrap(), 295);
    for id in [
        "gpt-4o",
        "gemini-2.5-flash-preview-tts",
        "gemini-3.5-flash/other",
    ] {
        assert!(matches!(
            VideoCounter::from_model(id),
            Err(Error::UnsupportedModality {
                modality: Modality::Video,
                ..
            })
        ));
    }
}

#[cfg(all(feature = "snapshot", feature = "all-tokenizers"))]
#[test]
fn v1_snapshots_only_use_their_own_media_assignments() {
    use stopdividingbyfour_runtime::snapshot::BoundSnapshot;
    let snapshot =
        BoundSnapshot::from_json(include_str!(concat!(env!("OUT_DIR"), "/snapshot.json"))).unwrap();
    let id = "gemini-3.5-flash";
    let downloaded = snapshot.model(id).unwrap();
    assert!(downloaded.supports(Modality::Audio));
    assert!(!downloaded.supports(Modality::Video));
    assert!(Model::from_id(id).unwrap().supports(Modality::Video));
}

#[cfg(all(feature = "estimate", feature = "all-tokenizers"))]
#[test]
fn multimodal_totals_keep_the_soundtrack_in_video() {
    use stopdividingbyfour_runtime::{AudioInput, ContentPart, ImageInput};
    let model = Model::from_id("gemini-3.5-flash").unwrap();
    let clip = VideoInput::from_secs(2);
    let parts = vec![
        ContentPart::Text("Summarize"),
        ContentPart::Video(clip),
        ContentPart::Video(clip.with_audio(false)),
        ContentPart::Image(ImageInput::new(32, 32).unwrap()),
        ContentPart::Audio(AudioInput::from_secs(1)),
    ];
    let tokens = model.count_estimate(&parts).unwrap();
    assert!(tokens.text > 0);
    assert_eq!(tokens.image, 1120);
    assert_eq!(tokens.audio, 25);
    assert_eq!(tokens.video, 350);
    assert_eq!(tokens.total(), tokens.text + 1120 + 25 + 350);
    assert!(Model::from_id("gpt-4o")
        .unwrap()
        .count_estimate(clip)
        .is_err());
    #[cfg(feature = "exact")]
    assert_eq!(model.count_exact([clip]).unwrap().video, 200);
}
