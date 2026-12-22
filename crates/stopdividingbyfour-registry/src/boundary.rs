use crate::{AudioSpecId, EstimatorId, ImageSpecId, ModelId, TokenizerId};

/// A lookup layer. A miss delegates to the next registry, an error stops resolution.
/// Closures can supply a single override or wrap a user-provided store.
pub trait ModelRegistry<T, E> {
    /// Returns a model, a miss, or an error from the selected registry.
    fn lookup(&self, id: &str) -> Result<Option<T>, E>;

    /// Try this registry first and consult the fallback only on a miss.
    fn or<R: ModelRegistry<T, E>>(self, fallback: R) -> impl ModelRegistry<T, E>
    where
        Self: Sized,
    {
        move |id: &str| match self.lookup(id)? {
            Some(entry) => Ok(Some(entry)),
            None => fallback.lookup(id),
        }
    }
}

impl<T, E, F: Fn(&str) -> Result<Option<T>, E>> ModelRegistry<T, E> for F {
    fn lookup(&self, id: &str) -> Result<Option<T>, E> {
        self(id)
    }
}

/// Maps a modality marker type to its specification identifier type.
pub trait ModalityTarget {
    /// The modality-specific identifier type.
    type Id<'a>;
}

/// Marker type for text modality resolution in [`ModelResolver`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Text;

impl ModalityTarget for Text {
    type Id<'a> = TokenizerId<'a>;
}

/// Marker type for image modality resolution in [`ModelResolver`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Image;

impl ModalityTarget for Image {
    type Id<'a> = ImageSpecId<'a>;
}

/// Marker type for audio modality resolution in [`ModelResolver`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Audio;

impl ModalityTarget for Audio {
    type Id<'a> = AudioSpecId<'a>;
}

// A provider prefix cannot capture a different repository owner. A user
// registry can still declare an explicit prefix within its own namespace.
pub(crate) fn prefix_matches(model: &str, prefix: &str) -> bool {
    model.starts_with(prefix) && (!model.contains('/') || prefix.contains('/'))
}

/// Maps a provider or checkpoint model ID to a modality-specific target using exact-first,
/// longest-prefix-second matching.
///
/// The type parameter `M` selects the modality ([`Text`], [`Image`], or [`Audio`]) so a single
/// catalog can implement resolution for multiple modalities independently.
pub trait ModelResolver<M: ModalityTarget = Text> {
    /// Looks up an exact, case-sensitive model ID.
    fn exact(&self, model: &str) -> Option<M::Id<'_>>;

    /// All `(prefix, target)` rules used when no exact model ID matches.
    fn prefixes(&self) -> impl Iterator<Item = (&str, M::Id<'_>)>;

    /// Exact ID first, then the longest matching prefix. The one place this rule lives.
    fn resolve(&self, model: ModelId<'_>) -> Option<M::Id<'_>> {
        let model = model.as_str();
        self.exact(model).or_else(|| {
            self.prefixes()
                .filter(|(prefix, _)| prefix_matches(model, prefix))
                .max_by_key(|(prefix, _)| prefix.len())
                .map(|(_, target)| target)
        })
    }
}

/// Maps a tokenizer ID to the estimator ID whose weights it uses.
pub trait EstimatorAssignment {
    /// The estimator assigned to `tokenizer`, if one exists.
    fn estimator(&self, tokenizer: TokenizerId<'_>) -> Option<EstimatorId<'_>>;
}

#[cfg(test)]
mod tests {
    use super::ModelRegistry;

    #[test]
    fn only_misses_reach_the_next_registry() {
        let private = |id: &str| match id {
            "private" => Ok(Some(1)),
            "broken" => Err("registry unavailable"),
            _ => Ok(None),
        };
        let fallback = |id: &str| {
            assert!(matches!(id, "public" | "unknown"));
            Ok((id == "public").then_some(2))
        };
        let registry = private.or(fallback);
        assert_eq!(registry.lookup("private"), Ok(Some(1)));
        assert_eq!(registry.lookup("public"), Ok(Some(2)));
        assert_eq!(registry.lookup("unknown"), Ok(None));
        assert_eq!(registry.lookup("broken"), Err("registry unavailable"));
    }
}
