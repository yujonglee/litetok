//! What `TextTokenizer::count_estimate`, `TextTokenizer::count_exact`, `Model::count_estimate`,
//! and `Model::count_exact` accept.

use alloc::{string::String, vec::Vec};
#[cfg(feature = "estimate")]
use core::convert::Infallible;

use stopdividingbyfour_core::{AudioInput, ImageInput};

/// Something that counts tokens in any [`Countable`] input, abstracting over estimated counts,
/// exact tokenization, or caller-supplied test doubles.
pub trait TokenCounter {
    /// Error returned when counting fails. Use [`core::convert::Infallible`] for infallible counters.
    type Error;

    /// Counts the tokens in `input`.
    fn count(&self, input: impl Countable) -> core::result::Result<usize, Self::Error>;
}

impl<T: TokenCounter + ?Sized> TokenCounter for &T {
    type Error = T::Error;

    #[inline]
    fn count(&self, input: impl Countable) -> core::result::Result<usize, Self::Error> {
        (**self).count(input)
    }
}

#[cfg(feature = "estimate")]
impl TokenCounter for crate::TextTokenizer {
    type Error = Infallible;

    #[inline]
    fn count(&self, input: impl Countable) -> core::result::Result<usize, Self::Error> {
        Ok(self.count_estimate(input))
    }
}

/// Wraps a [`TextTokenizer`](crate::TextTokenizer) so [`TokenCounter::count`] uses exact encoding
/// ([`TextTokenizer::count_exact`](crate::TextTokenizer::count_exact)).
#[cfg(feature = "exact")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Exact(pub crate::TextTokenizer);

#[cfg(feature = "exact")]
impl TokenCounter for Exact {
    type Error = crate::Error;

    #[inline]
    fn count(&self, input: impl Countable) -> crate::Result<usize> {
        self.0.count_exact(input)
    }
}

/// Something whose tokens can be counted: texts, optional images and audio clips, plus a fixed
/// number of framing overhead tokens.
///
/// Each text is counted on its own and the counts are added. Implement it on a request type to
/// count a whole multimodal request in one call without allocating an intermediate list.
pub trait Countable {
    /// Calls `each` with every text part to count.
    fn texts(&self, each: &mut dyn FnMut(&str));

    /// Calls `each` with every image part to count. Defaults to no images.
    #[inline]
    fn images(&self, _each: &mut dyn FnMut(ImageInput)) {}

    /// Calls `each` with every audio part to count. Defaults to no audio.
    #[inline]
    fn audio(&self, _each: &mut dyn FnMut(AudioInput)) {}

    /// Tokens added on top of the parts, such as chat message framing.
    #[inline]
    fn overhead(&self) -> usize {
        0
    }
}

impl Countable for str {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        each(self)
    }
}

impl Countable for String {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        each(self)
    }
}

impl Countable for ImageInput {
    #[inline]
    fn texts(&self, _each: &mut dyn FnMut(&str)) {}

    #[inline]
    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        each(*self)
    }
}

impl Countable for AudioInput {
    #[inline]
    fn texts(&self, _each: &mut dyn FnMut(&str)) {}

    #[inline]
    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        each(*self)
    }
}

/// One multimodal content part: text, image, or audio.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContentPart<'a> {
    /// A plain text segment.
    Text(&'a str),
    /// An image described by its scalar dimensions and detail level.
    Image(ImageInput),
    /// An audio clip described by its duration.
    Audio(AudioInput),
}

impl Countable for ContentPart<'_> {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        if let Self::Text(text) = *self {
            each(text);
        }
    }

    #[inline]
    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        if let Self::Image(image) = *self {
            each(image);
        }
    }

    #[inline]
    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        if let Self::Audio(audio) = *self {
            each(audio);
        }
    }
}

impl<T: Countable + ?Sized> Countable for &T {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        (**self).texts(each)
    }

    #[inline]
    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        (**self).images(each)
    }

    #[inline]
    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        (**self).audio(each)
    }

    #[inline]
    fn overhead(&self) -> usize {
        (**self).overhead()
    }
}

impl<T: Countable> Countable for [T] {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        self.iter().for_each(|item| item.texts(each))
    }

    #[inline]
    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        self.iter().for_each(|item| item.images(each))
    }

    #[inline]
    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        self.iter().for_each(|item| item.audio(each))
    }

    #[inline]
    fn overhead(&self) -> usize {
        self.iter().map(Countable::overhead).sum()
    }
}

impl<T: Countable, const N: usize> Countable for [T; N] {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        self.as_slice().texts(each)
    }

    #[inline]
    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        self.as_slice().images(each)
    }

    #[inline]
    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        self.as_slice().audio(each)
    }

    #[inline]
    fn overhead(&self) -> usize {
        self.as_slice().overhead()
    }
}

impl<T: Countable> Countable for Vec<T> {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        self.as_slice().texts(each)
    }

    #[inline]
    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        self.as_slice().images(each)
    }

    #[inline]
    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        self.as_slice().audio(each)
    }

    #[inline]
    fn overhead(&self) -> usize {
        self.as_slice().overhead()
    }
}

/// Fixed tokens a provider adds around chat messages. The caller picks the values for its model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Framing {
    /// Added for every message.
    pub per_message: usize,
    /// Added for every message that has a name.
    pub per_name: usize,
    /// Added once, for the start of the reply.
    pub reply: usize,
}

impl Framing {
    /// No framing: only the texts are counted.
    pub const NONE: Self = Self {
        per_message: 0,
        per_name: 0,
        reply: 0,
    };
    /// OpenAI chat completions: 3 per message, 1 per name and 3 for the reply.
    pub const OPENAI: Self = Self {
        per_message: 3,
        per_name: 1,
        reply: 3,
    };
}

/// One chat message. Its role, content and name are each counted as text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Message<'a> {
    /// The role, such as `"user"`.
    pub role: &'a str,
    /// The participant's name, when the message has one.
    pub name: Option<&'a str>,
    /// The message text.
    pub content: &'a str,
}

/// Chat messages with the framing to add around them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Messages<'a> {
    /// The messages, in order.
    pub messages: &'a [Message<'a>],
    /// The fixed tokens added around them.
    pub framing: Framing,
}

impl Countable for Messages<'_> {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        for message in self.messages {
            each(message.role);
            each(message.content);
            if let Some(name) = message.name {
                each(name);
            }
        }
    }

    #[inline]
    fn overhead(&self) -> usize {
        let names = if self.framing.per_name == 0 {
            0
        } else {
            self.messages.iter().filter(|m| m.name.is_some()).count()
        };
        self.framing.per_message * self.messages.len()
            + self.framing.per_name * names
            + self.framing.reply
    }
}
