//! What `Tokenizer::count_estimate` and `Tokenizer::count_exact` accept.

use alloc::{string::String, vec::Vec};
#[cfg(feature = "estimate")]
use core::convert::Infallible;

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
impl TokenCounter for crate::Tokenizer {
    type Error = Infallible;

    #[inline]
    fn count(&self, input: impl Countable) -> core::result::Result<usize, Self::Error> {
        Ok(self.count_estimate(input))
    }
}

/// Wraps a [`Tokenizer`](crate::Tokenizer) so [`TokenCounter::count`] uses exact encoding
/// ([`Tokenizer::count_exact`](crate::Tokenizer::count_exact)).
#[cfg(feature = "exact")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Exact(pub crate::Tokenizer);

#[cfg(feature = "exact")]
impl TokenCounter for Exact {
    type Error = crate::Error;

    #[inline]
    fn count(&self, input: impl Countable) -> crate::Result<usize> {
        self.0.count_exact(input)
    }
}

/// Something whose tokens can be counted: one or more texts, plus a fixed number of tokens that
/// no text accounts for.
///
/// Each text is counted on its own and the counts are added. That differs from counting the
/// texts joined together, because a tokenizer can merge across the join.
///
/// Implement it on a request type to count the request in one call, without building a list.
pub trait Countable {
    /// Calls `each` with every text to count.
    fn texts(&self, each: &mut dyn FnMut(&str));

    /// Tokens added on top of the texts, such as chat message framing.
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

impl<T: Countable + ?Sized> Countable for &T {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        (**self).texts(each)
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
