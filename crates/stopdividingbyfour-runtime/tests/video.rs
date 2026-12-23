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
        assert_eq!(counter.count_ms(0).unwrap(), 0);
        assert_eq!(counter.count_ms(1000).unwrap(), budgets[0] + 5 + audio);
        for (resolution, budget) in [Default, Low, Medium, High].into_iter().zip(budgets) {
            let clip = VideoInput::from_ms(1500).with_resolution(resolution);
            assert_eq!(
                counter.count(clip.with_audio(false)).unwrap(),
                2 * (budget + 5)
            );
            assert_eq!(
                counter.count(clip.with_fps(0.5).unwrap()).unwrap(),
                budget + 5 + (audio * 3).div_ceil(2)
            );
            assert_eq!(
                counter.count(clip.with_fps(2.0).unwrap()).unwrap(),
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
    assert_eq!(counter.count(clip.with_fps(0.001).unwrap()).unwrap(), 76);
    let large = VideoInput::from_secs(u64::MAX).with_fps(24.0).unwrap();
    assert_eq!(counter.count(large).unwrap(), usize::MAX);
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

fn count(id: &str, input: VideoInput) -> usize {
    let counter = VideoCounter::from_model(id).unwrap();
    let expected = counter.count(input).unwrap();
    let model = Model::from_id(id).unwrap();
    assert_eq!(model.count_video(input).unwrap(), expected, "{id}");
    expected
}

#[test]
fn nova_sampling_caps_and_ambiguous_long_clips() {
    let minute = VideoInput::from_secs(60);
    for id in ["amazon.nova-pro-v1:0", "amazon.nova-lite-v1:0"] {
        assert_eq!(count(id, minute), 17_280);
        assert_eq!(count(id, minute.with_audio(false)), 17_280);
        for seconds in [960, 961, 1200, 5400] {
            assert_eq!(count(id, VideoInput::from_secs(seconds)), 276_480);
        }
    }
    for (id, cap) in [
        ("amazon.nova-premier-v1:0", 3200),
        ("amazon.nova-2-lite-v1:0", 960),
    ] {
        let counter = VideoCounter::from_model(id).unwrap();
        assert_eq!(counter.count_ms(cap * 1000).unwrap(), cap as usize * 288);
        assert!(counter.count_ms(cap * 1000 + 1).is_err());
    }
    assert!(VideoCounter::from_model("amazon.nova-micro-v1:0").is_err());
}

#[test]
fn mimo_pairs_timestamps_markers_and_optional_soundtrack() {
    let id = "mimo-v2.6-pro";
    let hd = VideoInput::from_secs(60).with_dimensions(1920, 1080);
    assert_eq!(count(id, hd), 17_240);
    assert_eq!(
        count(id, hd.with_resolution(VideoResolution::High)),
        123_080
    );
    assert_eq!(count(id, hd.with_audio(false)), 16_862);
    assert_eq!(count(id, hd.with_fps(5.0).unwrap()), 42_830);
    let small = VideoInput::from_ms(1250).with_dimensions(144, 80);
    assert_eq!(count(id, small), 38);
    assert_eq!(count(id, small.with_fps(2.01).unwrap()), 42);
    let capped = VideoInput::from_ms(1_024_001)
        .with_dimensions(1920, 1080)
        .with_audio(false);
    assert_eq!(count(id, capped), 128_002);
}

#[test]
fn dashscope_native_frame_rate_fractional_clip_and_total_pixel_caps() {
    let vl = "qwen3-vl-plus";
    let file = |ms: u64| {
        VideoInput::from_ms(ms)
            .with_dimensions(1280, 720)
            .with_source_frames((ms * 30 / 1000) as u32)
    };
    assert_eq!(count(vl, file(10_600)), 6536);
    assert_eq!(count(vl, file(10_000)), 5942);
    assert_eq!(count("qwen3-omni-flash", file(10_000)), 6067);
    assert_eq!(count("qwen3.5-omni-plus", file(10_000)), 6012);
    assert_eq!(
        count("qwen3.5-omni-plus", file(10_000).with_audio(false)),
        5942
    );
    assert_eq!(count(vl, file(1_200_000)), 120_002);
    assert_eq!(count("qwen3.5-plus", file(4_200_000)), 240_002);
    assert_eq!(count("qwen3-omni-flash", file(100_000)), 17_380);
    assert_eq!(count("qwen3.5-omni-plus", file(1_200_000)), 165_074);
    let clip = VideoInput::from_ms(3500)
        .with_dimensions(336, 368)
        .with_fps(1.5)
        .unwrap();
    assert_eq!(count(vl, clip.with_source_frames(6)), 362);
    assert_eq!(count(vl, clip.with_source_frames(105)), 242);
    let frames = VideoInput::from_ms(0)
        .with_dimensions(336, 368)
        .with_sampled_frames(5);
    assert_eq!(count(vl, frames), 362);
    assert_eq!(count("qwen3-omni-flash", frames), 362);
    assert_eq!(count("qwen3.5-omni-plus", frames), 362);
    let mut short = frames;
    short.duration_ms = 1;
    assert_eq!(count("qwen3-omni-flash", short), 375);
    assert_eq!(count("qwen3.5-omni-plus", short), 369);
}

#[test]
fn hosted_reads_and_visual_budgets() {
    let read = VideoInput::from_secs(2)
        .with_dimensions(768, 432)
        .with_sampled_frames(4);
    assert_eq!(count("gpt-6.3-astra", read), 1656);
    assert_eq!(count("gpt-6.3-astra", read.with_audio(false)), 1616);
    let clip = VideoInput::from_secs(5).with_dimensions(1280, 720);
    assert_eq!(count("perceptron-mk1", clip), 4600);
    let seed = VideoInput::from_secs(4)
        .with_dimensions(1920, 1080)
        .with_source_frames(100);
    assert_eq!(count("seed-2-0-lite-260428", seed), 6169);
    assert_eq!(count("seed-2-0-mini-260428", seed.with_audio(false)), 6144);
    assert_eq!(count("seed-2-0-pro-260328", seed), 6144);
    assert_eq!(
        count("seed-2-0-pro-260328", seed.with_source_frames(9)),
        3456
    );
}

#[test]
fn embedding_estimates_follow_the_selected_api() {
    let minute = VideoInput::from_secs(60);
    let cloud = "vertex_ai/gemini-embedding-2";
    assert_eq!(count("gemini-embedding-2", minute), 2112);
    assert_eq!(count(cloud, minute), 6060);
    assert_eq!(count(cloud, minute.with_audio(false)), 3960);
    assert_eq!(count(cloud, minute.with_fps(0.5).unwrap()), 4080);
    assert_eq!(count("marengo3.5", minute), 200_000);
    assert_eq!(count("marengo3.5", minute.with_audio(false)), 133_333);
    let jina = "jinaai/jina-embeddings-v5.1-omni-small";
    assert_eq!(
        count(
            jina,
            minute.with_dimensions(640, 360).with_source_frames(60)
        ),
        3520
    );
    assert_eq!(
        count(
            jina,
            minute.with_dimensions(320, 320).with_sampled_frames(3)
        ),
        200
    );
    let voyage = "voyage-multimodal-3.5";
    let clip = minute.with_dimensions(640, 360);
    assert_eq!(count(voyage, clip.with_source_frames(61)), 12_342);
    assert_eq!(count(voyage, clip.with_fps(1.0).unwrap()), 12_342);
    assert_eq!(
        count(
            voyage,
            minute.with_dimensions(100, 100).with_sampled_frames(3)
        ),
        89
    );
    assert_eq!(
        count(
            voyage,
            minute.with_dimensions(1920, 1080).with_sampled_frames(2)
        ),
        3571
    );
}

#[test]
fn upstream_processor_visual_positions_use_actual_frames() {
    let frames = VideoInput::from_ms(0).with_sampled_frames(5);
    for (id, tokens) in [
        ("OpenGVLab/InternVL3_5-8B", 1280),
        ("llava-hf/llava-onevision-qwen2-7b-ov-hf", 981),
        ("llava-hf/LLaVA-NeXT-Video-7B-hf", 720),
        ("LanguageBind/Video-LLaVA-7B-hf", 1285),
        ("lmms-lab/LLaVA-Video-7B-Qwen2", 1050),
        ("HuggingFaceTB/SmolVLM2-2.2B-Instruct", 405),
        ("HuggingFaceTB/SmolVLM2-500M-Video-Instruct", 320),
        ("THUDM/cogvlm2-video-llama3-chat", 330),
        ("allenai/Molmo2-8B", 405),
        ("nvidia/NVIDIA-Nemotron-Nano-12B-v2-VL-BF16", 1280),
    ] {
        assert_eq!(count(id, frames), tokens, "{id}");
    }
    for (id, w, h, tokens) in [
        ("google/gemma-4-E4B-it", 384, 384, 320),
        ("tencent/Hy4", 640, 320, 1050),
        ("tencent/Hy4-flash", 320, 640, 1100),
        ("MiniMaxAI/MiniMax-M3", 336, 280, 360),
        ("zai-org/GLM-4.6V", 336, 280, 360),
        ("moonshotai/Kimi-K2.6", 336, 280, 240),
        ("meta-models/Muse-Spark-Open-816B-A42B", 336, 280, 360),
        ("Qwen/Qwen2.5-VL-7B-Instruct", 560, 560, 1200),
        ("Qwen/Qwen3-VL-8B-Instruct", 320, 320, 300),
        ("nvidia/Cosmos-Reason2-8B", 320, 320, 300),
        (
            "nvidia/Nemotron-3-Nano-Omni-30B-A3B-Reasoning-BF16",
            512,
            512,
            768,
        ),
        ("jinaai/jina-embeddings-v5.1-omni-small", 640, 352, 660),
    ] {
        assert_eq!(count(id, frames.with_dimensions(w, h)), tokens, "{id}");
    }
}

#[test]
fn zero_audio_duration_still_requires_actual_frames() {
    let silent = VideoInput::from_ms(0)
        .with_audio(false)
        .with_dimensions(768, 448);
    for id in [
        "gpt-6.3-astra",
        "OpenGVLab/InternVL3_5-8B",
        "MiniMaxAI/MiniMax-M3",
        "google/gemma-4-E4B-it",
    ] {
        assert!(
            matches!(
                VideoCounter::from_model(id).unwrap().count(silent),
                Err(Error::InvalidVideo(_))
            ),
            "{id}"
        );
    }
    let read = silent.with_dimensions(768, 432).with_sampled_frames(4);
    assert_eq!(count("gpt-6.3-astra", read), 1616);
}

#[test]
fn missing_and_conflicting_metadata_are_errors() {
    let clip = VideoInput::from_secs(5);
    let hd = clip.with_dimensions(1920, 1080);
    let samples = hd.with_sampled_frames(4);
    for (id, input) in [
        ("mimo-v2.6-flash", clip),
        ("mimo-v2.6-flash", hd.with_fps(10.001).unwrap()),
        ("qwen3-vl-plus", hd),
        ("qwen3-vl-plus", samples.with_source_frames(10)),
        ("qwen3-vl-plus", samples.with_fps(2.0).unwrap()),
        ("qwen3-vl-plus", hd.with_source_frames(0)),
        ("gpt-6.3-astra", hd),
        ("gpt-6.3-astra", samples.with_dimensions(6401, 4800)),
        ("gpt-6.3-astra", samples.with_sampled_frames(16385)),
        ("amazon.nova-lite-v1:0", clip.with_fps(2.0).unwrap()),
        ("seed-2-0-lite-260428", hd),
        ("voyage-multimodal-3.5", hd.with_source_frames(1)),
        ("google/gemma-4-E4B-it", samples.with_dimensions(0, 384)),
        ("gemini-embedding-2", VideoInput::from_secs(121)),
        ("vertex_ai/gemini-embedding-2", VideoInput::from_secs(121)),
        ("MiniMaxAI/MiniMax-M3", samples),
    ] {
        assert!(
            matches!(
                Model::from_id(id).unwrap().count_video(input),
                Err(Error::InvalidVideo(_))
            ),
            "{id}"
        );
    }
}
