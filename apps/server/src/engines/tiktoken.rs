use std::str::FromStr;

use stopdividingbyfour::Countable;
use stopdividingbyfour_registry::LabelSource;
use stopdividingbyfour_tokenizers::tiktoken::Encoding;

#[derive(Clone, Copy)]
pub struct TiktokenCounter(Encoding);

impl TiktokenCounter {
    pub fn from_name(name: &str) -> Option<Self> {
        Encoding::from_str(name).ok().map(Self)
    }

    pub fn from_sources(sources: &[LabelSource]) -> Option<Self> {
        sources.iter().find_map(|source| match source {
            LabelSource::Tiktoken { encoding } => Self::from_name(encoding),
            _ => None,
        })
    }

    pub fn count(&self, input: &(impl Countable + ?Sized)) -> usize {
        let bpe = self.0.bpe();
        let mut total = input.overhead();
        input.texts(&mut |text| {
            total += bpe.encode_ordinary(text).len();
        });
        total
    }
}
