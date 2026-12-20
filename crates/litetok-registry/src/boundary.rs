use crate::{EstimatorId, ModelId, TokenizerId};

/// Maps a provider or checkpoint model ID to its tokenizer ID.
pub trait ModelResolver {
    /// Looks up an exact, case-sensitive model ID.
    fn exact(&self, model: &str) -> Option<TokenizerId<'_>>;

    /// All `(prefix, tokenizer_id)` rules used when no exact model ID matches.
    fn prefixes(&self) -> impl Iterator<Item = (&str, TokenizerId<'_>)>;

    /// Exact ID first, then the longest matching prefix. The one place this rule lives.
    fn resolve(&self, model: ModelId<'_>) -> Option<TokenizerId<'_>> {
        let model = model.as_str();
        self.exact(model).or_else(|| {
            self.prefixes()
                .filter(|(prefix, _)| model.starts_with(prefix))
                .max_by_key(|(prefix, _)| prefix.len())
                .map(|(_, id)| id)
        })
    }
}

/// Maps a tokenizer ID to the estimator ID whose weights it uses.
pub trait EstimatorAssignment {
    /// The estimator assigned to `tokenizer`, if one exists.
    fn estimator(&self, tokenizer: TokenizerId<'_>) -> Option<EstimatorId<'_>>;
}
