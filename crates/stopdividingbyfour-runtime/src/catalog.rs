use stopdividingbyfour_registry::{
    Audio, AudioSpecId, EstimatorAssignment, EstimatorId, Image, ImageSpecId, ModelResolver, Text,
    TokenizerId, Video, VideoSpecId,
};

use crate::TextTokenizer;

impl crate::ModelRegistry<crate::ModelSpec, core::convert::Infallible> for BundledCatalog {
    fn lookup(&self, id: &str) -> Result<Option<crate::ModelSpec>, core::convert::Infallible> {
        Ok(Self::spec(id))
    }
}

impl BundledCatalog {
    /// Immutable source manifests embedded with this build's trained weights.
    pub fn training_manifests() -> &'static [(&'static str, &'static str)] {
        crate::model::TRAINING_MANIFESTS
    }

    pub(crate) fn spec(id: &str) -> Option<crate::ModelSpec> {
        let model = crate::ModelId::new(id)?;
        let tokenizer = ModelResolver::<Text>::resolve(&Self, model);
        let image = ModelResolver::<Image>::resolve(&Self, model);
        let audio = ModelResolver::<Audio>::resolve(&Self, model);
        let video = ModelResolver::<Video>::resolve(&Self, model);
        #[cfg(feature = "estimate")]
        let request = crate::request_model(id).is_some();
        #[cfg(not(feature = "estimate"))]
        let request = false;
        let mut spec = if request {
            crate::ModelSpec::request(id)?
                .with_assignment(crate::EstimatorId::new(tokenizer?.as_str()))
        } else if let Some(tokenizer) = tokenizer.filter(|id| {
            // Disabled entries can still block a broader text prefix. Keep media
            // independent of those entries and of the enabled text features.
            #[cfg(feature = "exact")]
            if ModelResolver::<Text>::allows_exact(&Self, model)
                && crate::model::ENCODERS
                    .iter()
                    .any(|(name, _)| *name == id.as_str())
            {
                return true;
            }
            TextTokenizer::index_of(id.as_str()).is_some()
        }) {
            let spec = crate::ModelSpec::text(tokenizer.as_str())?;
            #[cfg(feature = "estimate")]
            let spec = spec.with_assignment(Self.estimator(tokenizer));
            if ModelResolver::<Text>::allows_exact(&Self, model) {
                spec
            } else {
                spec.checkpoint()
            }
        } else if image.is_some() || audio.is_some() || video.is_some() {
            crate::ModelSpec::default()
        } else {
            return None;
        };
        if let Some(image) = image {
            spec = spec.with_image(image);
        }
        if let Some(audio) = audio {
            spec = spec.with_audio(audio);
        }
        if let Some(video) = video {
            spec = spec.with_video(video);
        }
        Some(spec)
    }
}

/// The per-modality model catalog and tokenizer-to-estimator assignment compiled into this build.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BundledCatalog;

impl ModelResolver<Text> for BundledCatalog {
    fn allows_exact(&self, model: crate::ModelId<'_>) -> bool {
        if ModelResolver::<Text>::exact(self, model.as_str()).is_some() {
            return crate::model::WITHOUT_ENCODER
                .binary_search(&model.as_str())
                .is_err();
        }
        ModelResolver::<Text>::matching_prefix(self, model).is_some_and(|(prefix, _)| {
            crate::model::WITHOUT_ENCODER_PREFIXES
                .binary_search(&prefix)
                .is_err()
        })
    }

    fn exact(&self, model: &str) -> Option<TokenizerId<'_>> {
        crate::model::MODELS
            .binary_search_by_key(&model, |&(name, _)| name)
            .ok()
            .and_then(|i| TokenizerId::new(crate::model::MODELS[i].1))
    }

    fn prefixes(&self) -> impl Iterator<Item = (&str, TokenizerId<'_>)> {
        crate::model::PREFIXES
            .iter()
            .map(|&(prefix, id)| (prefix, TokenizerId::new(id).unwrap()))
    }
}

impl ModelResolver<Image> for BundledCatalog {
    fn exact(&self, model: &str) -> Option<ImageSpecId<'_>> {
        crate::model::IMAGE_MODELS
            .binary_search_by_key(&model, |&(name, _)| name)
            .ok()
            .and_then(|i| ImageSpecId::new(crate::model::IMAGE_MODELS[i].1))
    }

    fn prefixes(&self) -> impl Iterator<Item = (&str, ImageSpecId<'_>)> {
        crate::model::IMAGE_PREFIXES
            .iter()
            .map(|&(prefix, id)| (prefix, ImageSpecId::new(id).unwrap()))
    }
}

impl ModelResolver<Audio> for BundledCatalog {
    fn exact(&self, model: &str) -> Option<AudioSpecId<'_>> {
        crate::model::AUDIO_MODELS
            .binary_search_by_key(&model, |&(name, _)| name)
            .ok()
            .and_then(|i| AudioSpecId::new(crate::model::AUDIO_MODELS[i].1))
    }

    fn prefixes(&self) -> impl Iterator<Item = (&str, AudioSpecId<'_>)> {
        crate::model::AUDIO_PREFIXES
            .iter()
            .map(|&(prefix, id)| (prefix, AudioSpecId::new(id).unwrap()))
    }
}

impl ModelResolver<Video> for BundledCatalog {
    fn exact(&self, model: &str) -> Option<VideoSpecId<'_>> {
        crate::model::VIDEO_MODELS
            .binary_search_by_key(&model, |&(name, _)| name)
            .ok()
            .and_then(|i| VideoSpecId::new(crate::model::VIDEO_MODELS[i].1))
    }

    fn prefixes(&self) -> impl Iterator<Item = (&str, VideoSpecId<'_>)> {
        crate::model::VIDEO_PREFIXES
            .iter()
            .map(|&(prefix, id)| (prefix, VideoSpecId::new(id).unwrap()))
    }
}

impl EstimatorAssignment for BundledCatalog {
    fn estimator(&self, tokenizer: TokenizerId<'_>) -> Option<EstimatorId<'_>> {
        let index = TextTokenizer::index_of(tokenizer.as_str())?;
        #[cfg(feature = "estimate")]
        {
            Some(crate::model::TOKENIZERS[index].estimator())
        }
        #[cfg(not(feature = "estimate"))]
        {
            EstimatorId::new(crate::model::TOKENIZERS[index].name())
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::{fixture, rstest};
    use stopdividingbyfour_registry::{AudioCatalog, ImageCatalog, ModelCatalog, VideoCatalog};

    use super::*;
    use crate::{
        AudioCounter, ContentPart, Error, ImageCounter, ImageDetail, ImageInput, Model, ModelId,
        VideoCounter,
    };

    #[fixture]
    fn bundled_model_catalog() -> ModelCatalog {
        ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap()
    }

    #[rstest]
    fn bundled_catalog_matches_model_catalog_for_every_model_and_prefix(
        bundled_model_catalog: ModelCatalog,
    ) {
        let mut model_count = 0;
        for (model, expected) in bundled_model_catalog.models() {
            let id = ModelId::new(model).unwrap();
            let bundled = ModelResolver::<Text>::resolve(&BundledCatalog, id);
            if TextTokenizer::from_id(expected).is_ok() {
                assert_eq!(bundled, Some(expected), "model {model}");
            } else {
                assert!(bundled.is_none_or(|id| id == expected), "model {model}");
            }
            assert_eq!(
                bundled_model_catalog.resolve(id),
                Some(expected),
                "model {model}"
            );
            model_count += 1;
        }
        assert!(model_count > 0);

        let mut prefix_count = 0;
        for (prefix, _) in bundled_model_catalog.prefixes() {
            let probe = format!("{prefix}stopdividingbyfour-probe-suffix");
            let id = ModelId::new(&probe).unwrap();
            let expected = bundled_model_catalog.resolve(id).unwrap();
            let bundled = ModelResolver::<Text>::resolve(&BundledCatalog, id);
            if TextTokenizer::from_id(expected).is_ok() {
                assert_eq!(bundled, Some(expected), "prefix {prefix}");
            } else {
                assert!(bundled.is_none_or(|id| id == expected), "prefix {prefix}");
            }
            prefix_count += 1;
        }
        assert!(prefix_count > 0);
    }

    #[rstest]
    fn bundled_media_catalogs_match_source_manifests() {
        macro_rules! assert_catalog {
            ($kind:ident, $catalog:ident, $counter:ident) => {{
                let source = $catalog::read($catalog::bundled_dir()).unwrap();
                let bundled = $counter::all().map(|counter| (counter.id(), counter.formula()));
                let entries = source.entries().map(|entry| (entry.id(), entry.formula));
                assert_eq!(bundled.collect::<Vec<_>>(), entries.collect::<Vec<_>>());
                assert!(ModelResolver::<$kind>::prefixes(&BundledCatalog).eq(source.prefixes()));
                for (model, expected) in source.models() {
                    let id = ModelId::new(model).unwrap();
                    assert_eq!(
                        ModelResolver::<$kind>::resolve(&BundledCatalog, id),
                        Some(expected),
                        "{} model {model}",
                        stringify!($kind)
                    );
                }
            }};
        }
        assert_catalog!(Image, ImageCatalog, ImageCounter);
        assert_catalog!(Audio, AudioCatalog, AudioCounter);
        assert_catalog!(Video, VideoCatalog, VideoCounter);
    }

    #[rstest]
    #[case("computer-use-preview", 1024, 1024, ImageDetail::High, 581)]
    #[case("claude-opus-4@20250514", 1920, 1080, ImageDetail::Auto, 1560)]
    #[case("gemini-3-pro-image", 1024, 1024, ImageDetail::Auto, 560)]
    #[case("gemini-2.0-flash", 960, 540, ImageDetail::Auto, 1548)]
    #[case("google/gemma-4-31B-it", 640, 480, ImageDetail::Auto, 266)]
    #[case("google/gemma-4-31B-it", 2048, 1, ImageDetail::Auto, 280)]
    #[case("pixtral-12b-2409", 2048, 33, ImageDetail::Auto, 64)]
    #[case("mistral-small-2506", 3080, 58, ImageDetail::Low, 110)]
    #[case("mistral-medium-2508", 1540, 1540, ImageDetail::Auto, 3025)]
    #[case("Qwen/Qwen3-VL-8B-Instruct", 1040, 1024, ImageDetail::Auto, 1024)]
    #[case("Qwen/Qwen3-VL-8B-Instruct", 64, 64, ImageDetail::Auto, 64)]
    #[case("Qwen/Qwen3-VL-8B-Instruct", 2048, 2048, ImageDetail::Auto, 4096)]
    #[case("qwen3-vl-plus", 2048, 2048, ImageDetail::Auto, 2500)]
    #[case("Qwen/Qwen2-VL-2B-Instruct-AWQ", 1024, 1024, ImageDetail::Auto, 1225)]
    #[case("zai-org/GLM-4.6V", 14, 140, ImageDetail::Auto, 10)]
    #[case("MiniMaxAI/MiniMax-M3", 14, 140, ImageDetail::Auto, 5)]
    #[case("tencent/Hy4", 1024, 768, ImageDetail::Auto, 792)]
    #[case("tencent/HunyuanOCR", 32, 32, ImageDetail::Auto, 274)]
    #[case("moonshotai/Kimi-K2.5", 2048, 2048, ImageDetail::Auto, 4225)]
    #[case("moonshotai/Kimi-K3", 2048, 2048, ImageDetail::Auto, 5476)]
    #[case("meta-llama/Llama-4-Scout-17B-16E", 336, 336, ImageDetail::Auto, 144)]
    #[case(
        "meta-llama/Llama-4-Scout-17B-16E",
        1920,
        1080,
        ImageDetail::Auto,
        2304
    )]
    #[case("OpenGVLab/InternVL3-8B", 1024, 1024, ImageDetail::Auto, 2560)]
    #[case("LiquidAI/LFM2-VL-450M", 128, 128, ImageDetail::Auto, 64)]
    #[case("LiquidAI/LFM2-VL-450M", 1024, 1024, ImageDetail::Auto, 1280)]
    #[case("command-a-vision-07-2025", 768, 768, ImageDetail::Auto, 256)]
    #[case("command-a-vision-07-2025", 769, 768, ImageDetail::Auto, 1280)]
    #[case("command-a-vision-07-2025", 10000, 20000, ImageDetail::High, 2304)]
    #[case(
        "CohereLabs/command-a-plus-05-2026-bf16",
        512,
        512,
        ImageDetail::Auto,
        259
    )]
    #[case(
        "CohereLabs/command-a-plus-05-2026-bf16",
        1024,
        512,
        ImageDetail::Auto,
        773
    )]
    #[case("thinkingmachines/Inkling", 400, 400, ImageDetail::Auto, 110)]
    #[case("thinkingmachines/Inkling-2-Mini", 400, 400, ImageDetail::Auto, 100)]
    #[case("voyage-multimodal-3", 200, 200, ImageDetail::Auto, 89)]
    #[case("voyage-multimodal-3", 2000, 2000, ImageDetail::Auto, 3571)]
    #[case("deepseek-flash", 1920, 1080, ImageDetail::Auto, 968)]
    #[case("deepseek-flash", 2000, 2000, ImageDetail::Low, 184)]
    #[case("deepseek-ai/DeepSeek-V4.1-Flash", 2000, 2000, ImageDetail::Auto, 994)]
    #[case("nvidia/nemotron-3.5-super-vl", 1920, 1080, ImageDetail::Auto, 2040)]
    #[case("nvidia/nemotron-3.5-super-vl", 4096, 4096, ImageDetail::Auto, 3306)]
    #[case(
        "microsoft/Phi-4-multimodal-instruct",
        896,
        448,
        ImageDetail::Auto,
        801
    )]
    fn image_examples_match_provider_and_checkpoint_defaults(
        #[case] model: &str,
        #[case] width: u32,
        #[case] height: u32,
        #[case] detail: ImageDetail,
        #[case] expected: usize,
    ) {
        let counter = ImageCounter::from_model(model).unwrap();
        assert_eq!(counter.count_dims(width, height, detail).unwrap(), expected);
    }

    #[rstest]
    fn same_text_tokenizer_resolves_different_image_rules() {
        let gpt4o = Model::from_id("gpt-4o").unwrap();
        let gpt51 = Model::from_id("gpt-5.1").unwrap();
        let gpt54 = Model::from_id("gpt-5.4").unwrap();

        if cfg!(any(feature = "all-tokenizers", feature = "o200k_base")) {
            assert_eq!(gpt4o.text().unwrap().name(), "o200k_base");
            assert_eq!(gpt51.text().unwrap().name(), "o200k_base");
            assert_eq!(gpt54.text().unwrap().name(), "o200k_base");
        }
        assert_eq!(gpt4o.image().unwrap().name(), "openai-tile-85-170");
        assert_eq!(gpt51.image().unwrap().name(), "openai-tile-70-140");
        assert_eq!(gpt54.image().unwrap().name(), "openai-patch-gpt-5.4");

        let img = ImageInput::new(1024, 1024)
            .unwrap()
            .with_detail(ImageDetail::High);
        assert_eq!(gpt4o.count_image(img).unwrap(), 765);
        assert_eq!(gpt51.count_image(img).unwrap(), 630);
        assert_eq!(gpt54.count_image(img).unwrap(), 1229);
    }

    #[cfg(feature = "estimate")]
    #[rstest]
    fn model_count_estimate_returns_multimodal_breakdown() {
        if !cfg!(any(feature = "all-tokenizers", feature = "o200k_base")) {
            return;
        }
        let model = Model::from_id("gpt-4o-audio-preview").unwrap();
        let parts = [
            ContentPart::Text("Hello, world!"),
            ContentPart::Image(
                ImageInput::new(1024, 1024)
                    .unwrap()
                    .with_detail(ImageDetail::High),
            ),
            ContentPart::Audio(crate::AudioInput::from_secs(10)),
        ];
        let breakdown = model.count_estimate(parts).unwrap();
        assert!(breakdown.text > 0);
        assert_eq!(breakdown.image, 765);
        assert_eq!(breakdown.audio, 100);
        assert_eq!(breakdown.overhead, 0);
        assert_eq!(
            breakdown.total(),
            breakdown.text + breakdown.image + breakdown.audio + breakdown.overhead
        );
    }

    #[cfg(all(feature = "exact", feature = "all-tokenizers"))]
    #[test]
    fn offline_exact_requires_the_requested_encoder() {
        assert!(TextTokenizer::from_model("gpt-4").unwrap().supports_exact());
        assert!(!TextTokenizer::from_model("gpt-oss-custom")
            .unwrap()
            .supports_exact());
        assert!(TextTokenizer::from_model("gpt-4o-mini")
            .unwrap()
            .supports_exact());
        let phi = TextTokenizer::from_model("microsoft/phi-4").unwrap();
        assert!(!phi.supports_exact());
        assert!(matches!(
            phi.encode("hello"),
            Err(Error::ExactUnavailable { .. })
        ));
    }

    #[rstest]
    fn from_model_resolves_supported() {
        if cfg!(any(feature = "all-tokenizers", feature = "o200k_base")) {
            let by_model = TextTokenizer::from_model("gpt-4o").unwrap();
            let by_name = TextTokenizer::from_name("o200k_base").unwrap();
            assert_eq!(by_model, by_name);
            #[cfg(feature = "estimate")]
            assert_eq!(by_model.estimator().as_str(), "o200k_base");
        } else {
            let err = TextTokenizer::from_model("gpt-4o").unwrap_err();
            assert_eq!(
                err,
                Error::UnknownModel {
                    name: "gpt-4o".into(),
                }
            );
        }
    }

    #[rstest]
    #[case::unknown("no-such-model-xyz")]
    #[case::invalid("bad model")]
    #[case::without_a_compiled_tokenizer("Qwen/Qwen-7B")]
    fn from_model_reports_unknown(#[case] model: &str) {
        let err = TextTokenizer::from_model(model).unwrap_err();
        assert_eq!(err, Error::UnknownModel { name: model.into() });
        assert_eq!(err.name(), model);
    }

    #[cfg(all(
        feature = "estimate",
        any(feature = "all-tokenizers", feature = "claude-4.7-5.x")
    ))]
    #[rstest]
    #[case::claude("claude-sonnet-5-5", "claude-4.7-5.x")]
    #[case::unmeasured_claude("claude-opus-5-5", "claude-4.7-5.x")]
    fn from_model_reports_unsupported(#[case] model: &str, #[case] tokenizer: &str) {
        let err = TextTokenizer::from_model(model).unwrap_err();
        assert_eq!(
            err,
            Error::UnsupportedTokenizer {
                model: model.into(),
                tokenizer: tokenizer.into(),
            }
        );
        assert_eq!(err.name(), model);
        assert!(err.to_string().contains(tokenizer));
    }

    #[test]
    fn a_blocked_text_prefix_preserves_independent_image_counting() {
        let model = Model::from_id("ft:gpt-4o:acme").unwrap();
        assert_eq!(model.image().unwrap().name(), "openai-tile-85-170");
        assert_eq!(
            model.text().map(|t| t.name()),
            TextTokenizer::from_name("o200k_base")
                .ok()
                .map(|t| t.name())
        );
    }

    #[rstest]
    fn direct_media_counter_lookup_works() {
        assert_eq!(
            ImageCounter::from_model("claude-sonnet-5-5")
                .unwrap()
                .name(),
            "anthropic-patch-4784"
        );
        assert_eq!(
            AudioCounter::from_model("gemini-2.5-flash").unwrap().name(),
            "gemini-audio-32tps"
        );
    }

    #[rstest]
    fn from_model_with_supports_custom_resolver_and_non_identity_assignment() {
        struct CustomCatalog {
            target_estimator: String,
        }

        impl ModelResolver<Text> for CustomCatalog {
            fn exact(&self, model: &str) -> Option<TokenizerId<'_>> {
                (model == "acme/internal-v1").then(|| TokenizerId::new("acme-tok").unwrap())
            }

            fn prefixes(&self) -> impl Iterator<Item = (&str, TokenizerId<'_>)> {
                core::iter::once(("acme/ft-", TokenizerId::new("acme-tok").unwrap()))
            }
        }

        impl EstimatorAssignment for CustomCatalog {
            fn estimator(&self, tokenizer: TokenizerId<'_>) -> Option<EstimatorId<'_>> {
                (tokenizer.as_str() == "acme-tok")
                    .then(|| EstimatorId::new(&self.target_estimator).unwrap())
            }
        }

        let Some(first) = TextTokenizer::all().next() else {
            return;
        };
        let custom = CustomCatalog {
            target_estimator: first.name().to_string(),
        };
        #[cfg(feature = "estimate")]
        {
            let exact_match =
                TextTokenizer::from_model_with("acme/internal-v1", &custom, &custom).unwrap();
            let prefix_match =
                TextTokenizer::from_model_with("acme/ft-2026", &custom, &custom).unwrap();
            assert_eq!(exact_match.name(), first.name());
            assert_eq!(prefix_match, exact_match);
            assert_eq!(exact_match.estimator(), first.estimator());
            #[cfg(feature = "exact")]
            assert!(!exact_match.supports_exact());
        }
        #[cfg(not(feature = "estimate"))]
        {
            assert_eq!(
                TextTokenizer::from_model_with("acme/internal-v1", &custom, &custom),
                Err(Error::UnsupportedTokenizer {
                    model: "acme/internal-v1".into(),
                    tokenizer: "acme-tok".into(),
                })
            );
        }
        assert_eq!(
            TextTokenizer::from_model_with("other/model", &custom, &custom),
            Err(Error::UnknownModel {
                name: "other/model".into(),
            })
        );

        let missing = CustomCatalog {
            target_estimator: "not-compiled-estimator".into(),
        };
        assert_eq!(
            TextTokenizer::from_model_with("acme/internal-v1", &missing, &missing),
            Err(Error::UnsupportedTokenizer {
                model: "acme/internal-v1".into(),
                tokenizer: "acme-tok".into(),
            })
        );
    }
}
