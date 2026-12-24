use stopdividingbyfour_runtime::{ImageCounter, ImageDetail};

#[test]
fn registry_image_counts() {
    use ImageDetail::{Auto, High, Low};

    for (spec, width, height, detail, expected) in [
        // The same sub-patch width distinguishes round, scale and clamp in smart_resize.
        ("qwen-patch-28-1280", 1, 384, Auto, 40),
        ("glm-patch-6144", 1, 384, Auto, 384),
        ("minimax-patch-576", 1, 384, Auto, 14),
        // Hunyuan adds a token per row and two boundaries after fitting the patch budget.
        ("hunyuan-ocr-patch-16384", 6001, 3840, Auto, 16_424),
        ("internvl-tile-448", 384, 384, Auto, 256),
        ("internvl-tile-448", 2048, 2048, Auto, 2560),
        ("internvl-tile-448", 20_000, 1, Auto, 3328),
        ("cohere-command-grid-256", 384, 384, Auto, 259),
        ("cohere-command-grid-256", 1920, 1080, Auto, 3343),
        ("cohere-command-grid-256", 6001, 3840, Auto, 3343),
        ("kimi-moonvit-16384", 29, 28, Auto, 2),
        ("kimi-moonvit-16384", 3840, 2048, Auto, 4136),
        ("kimi-moonvit-16384", 1, 20_000, Auto, 256),
        ("deepseek-v41-api", 28, 28, Auto, 184),
        ("deepseek-v41-api", 2000, 2000, Auto, 994),
        ("deepseek-v41-api", 2000, 2000, Low, 184),
        ("deepseek-v41-api", 1, 20_000, Auto, 1024),
        ("nemotron-grid-13312", 28, 28, Auto, 256),
        ("nemotron-grid-13312", 6001, 3840, Auto, 3312),
        ("nemotron-grid-13312", 20_000, 1, Auto, 625),
        ("phi4-tile-448", 384, 384, Auto, 545),
        ("phi4-tile-448", 6001, 3840, Auto, 6287),
        ("phi4-tile-448", 3840, 6001, Auto, 6321),
        ("phi4-tile-448", 1, 20_000, Auto, 1425),
        // /v2/chat usage.tokens.image_tokens.
        ("cohere-aya-vision", 1024, 768, Auto, 3343),
        ("cohere-command-vision", 1024, 768, Auto, 1287),
        ("cohere-command-vision", 1024, 768, Low, 259),
        ("cohere-aya-vision", 512, 512, High, 259),
        // /v2/embed meta.billed_units.image_tokens, including half-patch ties.
        ("cohere-embed-v4", 2048, 2048, Auto, 3027),
        ("cohere-embed-v5-pro", 2048, 2048, Auto, 2306),
        ("cohere-embed-v5-fast", 2049, 2049, Auto, 2405),
        ("cohere-embed-v4", 224, 224, Auto, 66),
        ("cohere-embed-v4", 2400, 1200, Auto, 3083),
        ("cohere-embed-v5-pro", 80, 80, Auto, 11),
        ("cohere-embed-v5-fast", 100, 400, Auto, 43),
        ("cohere-embed-v5-fast", 36, 36, Auto, 8),
        ("cohere-tile-256", 768, 768, Auto, 256),
        ("cohere-tile-256", 769, 768, Auto, 1280),
        // https://docs.cohere.com/docs/image-inputs uses eight tiles plus a preview.
        ("cohere-tile-256", 10_000, 20_000, High, 2304),
        ("cohere-tile-256", 10_000, 20_000, Low, 256),
        ("gemini-crop-258", 384, 384, Auto, 258),
        ("gemini-crop-258", 385, 384, Auto, 1032),
        ("gemini-crop-258", 3840, 2048, Auto, 3096),
        ("gemini-crop-258", 20_000, 1, Auto, 3096),
        ("gemma4-grid-280", 28, 28, Auto, 256),
        ("gemma4-grid-280", 1920, 1080, Auto, 264),
        ("gemma4-grid-280", 20_000, 1, Auto, 280),
        ("inkling-patch-40", 39, 40, Auto, 1),
        ("inkling-patch-40", 40, 40, Auto, 2),
        ("inkling-patch-40", 40, 41, Auto, 4),
        ("voyage-area-560", 28, 28, Auto, 89),
        ("voyage-area-560", 384, 385, Auto, 264),
        ("voyage-area-560", 1920, 1080, Auto, 3571),
        ("liquid-tile-512", 28, 28, Auto, 64),
        ("liquid-tile-512", 1024, 512, Auto, 242),
        ("liquid-tile-512", 1920, 1080, Auto, 2300),
        ("liquid-tile-512", 20_000, 1, Auto, 256),
        ("gemini-tile-258", 384, 384, Auto, 258),
        ("gemini-tile-258", 1920, 1080, Auto, 1548),
    ] {
        let counter = ImageCounter::from_name(spec).unwrap();
        assert_eq!(
            counter.count_dims(width, height, detail).unwrap(),
            expected,
            "{spec} {width}x{height} {detail:?}"
        );
    }
}
