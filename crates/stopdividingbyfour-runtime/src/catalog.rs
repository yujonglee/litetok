use crate::{EstimatorAssignment, EstimatorId, ModelResolver, Tokenizer, TokenizerId};

/// The model-to-tokenizer catalog and tokenizer-to-estimator assignment compiled into this build.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BundledCatalog;

impl ModelResolver for BundledCatalog {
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

impl EstimatorAssignment for BundledCatalog {
    fn estimator(&self, tokenizer: TokenizerId<'_>) -> Option<EstimatorId<'_>> {
        let index = Tokenizer::index_of(tokenizer.as_str())?;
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
    use stopdividingbyfour_registry::ModelCatalog;

    use super::*;
    use crate::{Error, ModelId};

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
            assert_eq!(BundledCatalog.resolve(id), Some(expected), "model {model}");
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
            assert_eq!(
                BundledCatalog.resolve(id),
                bundled_model_catalog.resolve(id),
                "prefix {prefix}"
            );
            prefix_count += 1;
        }
        assert!(prefix_count > 0);
    }

    #[rstest]
    fn from_model_resolves_supported() {
        if cfg!(any(feature = "all-tokenizers", feature = "o200k_base")) {
            let by_model = Tokenizer::from_model("gpt-4o").unwrap();
            let by_name = Tokenizer::from_name("o200k_base").unwrap();
            assert_eq!(by_model, by_name);
            #[cfg(feature = "estimate")]
            assert_eq!(by_model.estimator().as_str(), "o200k_base");
        } else {
            let err = Tokenizer::from_model("gpt-4o").unwrap_err();
            assert_eq!(
                err,
                Error::UnsupportedTokenizer {
                    model: "gpt-4o".into(),
                    tokenizer: "o200k_base".into(),
                }
            );
        }
    }

    #[rstest]
    #[case::unknown("no-such-model-xyz")]
    #[case::invalid("bad model")]
    fn from_model_reports_unknown(#[case] model: &str) {
        let err = Tokenizer::from_model(model).unwrap_err();
        assert_eq!(err, Error::UnknownModel { name: model.into() });
        assert_eq!(err.name(), model);
    }

    #[rstest]
    #[case::claude("claude-sonnet-5-5", "claude-4.7-5.x")]
    #[case::qwen("Qwen/Qwen3-8B", "qwen3")]
    fn from_model_reports_unsupported(#[case] model: &str, #[case] tokenizer: &str) {
        let err = Tokenizer::from_model(model).unwrap_err();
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
    fn from_model_with_supports_custom_resolver_and_non_identity_assignment() {
        struct CustomCatalog {
            target_estimator: String,
        }

        impl ModelResolver for CustomCatalog {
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

        let Some(first) = Tokenizer::all().next() else {
            return;
        };
        let custom = CustomCatalog {
            target_estimator: first.name().to_string(),
        };
        #[cfg(feature = "estimate")]
        {
            let exact_match =
                Tokenizer::from_model_with("acme/internal-v1", &custom, &custom).unwrap();
            let prefix_match =
                Tokenizer::from_model_with("acme/ft-2026", &custom, &custom).unwrap();
            assert_eq!(exact_match.name(), first.name());
            assert_eq!(prefix_match, exact_match);
            assert_eq!(exact_match.estimator(), first.estimator());
            #[cfg(feature = "exact")]
            assert!(!exact_match.supports_exact());
        }
        #[cfg(not(feature = "estimate"))]
        {
            assert_eq!(
                Tokenizer::from_model_with("acme/internal-v1", &custom, &custom),
                Err(Error::UnsupportedTokenizer {
                    model: "acme/internal-v1".into(),
                    tokenizer: "acme-tok".into(),
                })
            );
        }
        assert_eq!(
            Tokenizer::from_model_with("other/model", &custom, &custom),
            Err(Error::UnknownModel {
                name: "other/model".into(),
            })
        );

        let missing = CustomCatalog {
            target_estimator: "not-compiled-estimator".into(),
        };
        assert_eq!(
            Tokenizer::from_model_with("acme/internal-v1", &missing, &missing),
            Err(Error::UnsupportedTokenizer {
                model: "acme/internal-v1".into(),
                tokenizer: "acme-tok".into(),
            })
        );
    }
}
