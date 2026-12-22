use stopdividingbyfour_registry::{
    Audio, AudioSpecId, EstimatorAssignment, EstimatorId, Image, ImageSpecId, ModelResolver, Text,
    TokenizerId,
};

use crate::TextTokenizer;

impl crate::ModelRegistry<crate::Model, crate::Error> for BundledCatalog {
    fn lookup(&self, id: &str) -> crate::Result<Option<crate::Model>> {
        match crate::Model::from_id(id) {
            Err(crate::Error::UnknownModel { .. }) => Ok(None),
            result => result.map(Some),
        }
    }
}

/// The per-modality model catalog and tokenizer-to-estimator assignment compiled into this build.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BundledCatalog;

impl ModelResolver<Text> for BundledCatalog {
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
    use stopdividingbyfour_registry::{AudioCatalog, ImageCatalog, ModelCatalog};

    use super::*;
    use crate::{
        AudioCounter, ContentPart, Error, ImageCounter, ImageDetail, ImageInput, Model, ModelId,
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
        let images = ImageCatalog::read(ImageCatalog::bundled_dir()).unwrap();
        for (model, expected) in images.models() {
            let id = ModelId::new(model).unwrap();
            assert_eq!(
                ModelResolver::<Image>::resolve(&BundledCatalog, id),
                Some(expected),
                "image model {model}"
            );
        }
        let audio = AudioCatalog::read(AudioCatalog::bundled_dir()).unwrap();
        for (model, expected) in audio.models() {
            let id = ModelId::new(model).unwrap();
            assert_eq!(
                ModelResolver::<Audio>::resolve(&BundledCatalog, id),
                Some(expected),
                "audio model {model}"
            );
        }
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
    #[case::without_a_compiled_tokenizer("Qwen/Qwen3-8B")]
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
