use crate::{AudioSpecId, EstimatorId, ImageSpecId, ModelId, TokenizerId};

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
                .filter(|(prefix, _)| model.starts_with(prefix))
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
