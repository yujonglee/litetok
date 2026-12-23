use crate::{AudioSpecId, EstimatorId, ImageSpecId, ModelId, TokenizerId, VideoSpecId};

/// A lookup layer. A miss delegates to the next registry, an error stops resolution.
/// Closures can supply a single override or wrap a user-provided store.
pub trait ModelRegistry<T, E> {
    /// Returns a model, a miss, or an error from the selected registry.
    fn lookup(&self, id: &str) -> Result<Option<T>, E>;

    /// Adapt an external store's error type without turning failures into misses.
    fn map_err<F, U>(self, convert: F) -> MapErr<Self, F, E>
    where
        Self: Sized,
        F: Fn(E) -> U,
    {
        MapErr(self, convert, core::marker::PhantomData)
    }

    /// Try this registry first and consult the fallback only on a miss.
    fn or<R: ModelRegistry<T, E>>(self, fallback: R) -> Or<Self, R>
    where
        Self: Sized,
    {
        Or(self, fallback)
    }
}

/// A composed lookup keeps the thread-safety of both stores.
pub struct Or<A, B>(A, B);

impl<T, E, A: ModelRegistry<T, E>, B: ModelRegistry<T, E>> ModelRegistry<T, E> for Or<A, B> {
    fn lookup(&self, id: &str) -> Result<Option<T>, E> {
        match self.0.lookup(id)? {
            Some(entry) => Ok(Some(entry)),
            None => self.1.lookup(id),
        }
    }
}

/// A lookup with a converted error type.
pub struct MapErr<R, F, E>(R, F, core::marker::PhantomData<fn(E)>);

impl<T, E, U, R: ModelRegistry<T, E>, F: Fn(E) -> U> ModelRegistry<T, U> for MapErr<R, F, E> {
    fn lookup(&self, id: &str) -> Result<Option<T>, U> {
        self.0.lookup(id).map_err(&self.1)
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

/// Marker type for video modality resolution in [`ModelResolver`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Video;

impl ModalityTarget for Video {
    type Id<'a> = VideoSpecId<'a>;
}

// A provider prefix cannot capture a different repository owner. A user
// registry can still declare an explicit prefix within its own namespace.
#[doc(hidden)]
pub fn prefix_matches(model: &str, prefix: &str) -> bool {
    model.starts_with(prefix) && (!model.contains('/') || prefix.contains('/'))
}

pub(crate) fn longest_prefix<P: AsRef<str>, T>(
    model: &str,
    prefixes: impl Iterator<Item = (P, T)>,
) -> Option<(P, T)> {
    prefixes
        .filter(|(prefix, _)| prefix_matches(model, prefix.as_ref()))
        .max_by_key(|(prefix, _)| prefix.as_ref().len())
}

/// Maps a provider or checkpoint model ID to a modality-specific target using exact-first,
/// longest-prefix-second matching.
///
/// The type parameter `M` selects the modality ([`Text`], [`Image`], [`Audio`], or [`Video`]) so a single
/// catalog can implement resolution for multiple modalities independently.
pub trait ModelResolver<M: ModalityTarget = Text> {
    /// Looks up an exact, case-sensitive model ID.
    fn exact(&self, model: &str) -> Option<M::Id<'_>>;

    /// All `(prefix, target)` rules used when no exact model ID matches.
    fn prefixes(&self) -> impl Iterator<Item = (&str, M::Id<'_>)>;

    /// Whether the resolved tokenizer's built-in encoder applies to this ID.
    fn allows_exact(&self, _model: ModelId<'_>) -> bool {
        true
    }

    /// Keep the matched rule available for source-specific capabilities.
    fn matching_prefix(&self, model: ModelId<'_>) -> Option<(&str, M::Id<'_>)> {
        longest_prefix(model.as_str(), self.prefixes())
    }

    /// Exact ID first, then the longest matching prefix.
    fn resolve(&self, model: ModelId<'_>) -> Option<M::Id<'_>> {
        self.exact(model.as_str())
            .or_else(|| self.matching_prefix(model).map(|(_, target)| target))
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
