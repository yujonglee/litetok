use stopdividingbyfour::Countable;
use stopdividingbyfour_registry::LabelSource;
use stopdividingbyfour_tokenizers::tiktoken::{encoding, CoreBPE};

#[derive(Clone, Copy)]
pub struct TiktokenCounter(&'static CoreBPE);

impl TiktokenCounter {
    pub fn from_name(name: &str) -> Option<Self> {
        encoding(name).map(Self)
    }

    pub fn from_sources(sources: &[LabelSource]) -> Option<Self> {
        sources.iter().find_map(|source| match source {
            LabelSource::Tiktoken { encoding: name } => Self::from_name(name),
            _ => None,
        })
    }

    pub fn count(&self, input: &(impl Countable + ?Sized)) -> usize {
        let mut total = input.overhead();
        input.texts(&mut |text| {
            total += self.0.encode_ordinary(text).len();
        });
        total
    }
}
