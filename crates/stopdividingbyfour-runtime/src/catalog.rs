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
    use super::*;
    use crate::{Error, ModelId};
    use stopdividingbyfour_registry::ModelCatalog;

    #[test]
    fn bundled_catalog_matches_model_catalog_for_every_model_and_prefix() {
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        let mut model_count = 0;
        for (model, expected) in catalog.models() {
            let id = ModelId::new(model).unwrap();
            assert_eq!(BundledCatalog.resolve(id), Some(expected), "model {model}");
            assert_eq!(catalog.resolve(id), Some(expected), "model {model}");
            model_count += 1;
        }
        assert!(model_count > 0);

        let mut prefix_count = 0;
        for (prefix, _) in catalog.prefixes() {
            let probe = format!("{prefix}stopdividingbyfour-probe-suffix");
            let id = ModelId::new(&probe).unwrap();
            assert_eq!(
                BundledCatalog.resolve(id),
                catalog.resolve(id),
                "prefix {prefix}"
            );
            prefix_count += 1;
        }
        assert!(prefix_count > 0);
    }

    #[test]
    fn from_model_resolves_supported_and_reports_unknown_or_unsupported() {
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

        let unknown = Tokenizer::from_model("no-such-model-xyz").unwrap_err();
        assert_eq!(
            unknown,
            Error::UnknownModel {
                name: "no-such-model-xyz".into(),
            }
        );
        assert_eq!(unknown.name(), "no-such-model-xyz");

        let invalid = Tokenizer::from_model("bad model").unwrap_err();
        assert_eq!(
            invalid,
            Error::UnknownModel {
                name: "bad model".into(),
            }
        );

        let claude = Tokenizer::from_model("claude-sonnet-5-5").unwrap_err();
        assert_eq!(
            claude,
            Error::UnsupportedTokenizer {
                model: "claude-sonnet-5-5".into(),
                tokenizer: "claude-4.7-5.x".into(),
            }
        );
        assert_eq!(claude.name(), "claude-sonnet-5-5");
        assert!(claude.to_string().contains("claude-4.7-5.x"));

        let qwen = Tokenizer::from_model("Qwen/Qwen3-8B").unwrap_err();
        assert_eq!(
            qwen,
            Error::UnsupportedTokenizer {
                model: "Qwen/Qwen3-8B".into(),
                tokenizer: "qwen3".into(),
            }
        );
        assert_eq!(qwen.name(), "Qwen/Qwen3-8B");
        assert!(qwen.to_string().contains("qwen3"));
    }

    #[test]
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
