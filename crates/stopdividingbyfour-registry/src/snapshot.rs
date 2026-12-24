//! Portable, closed v1 vocabulary. Decode without going through a JSON value:
//! typed integers reject fractions and each record rejects duplicate keys.
use crate::{
    AudioFormula, AudioSpecId, EstimatorId, ImageFormula, ImageSpecId, ModelId, TargetFrame,
    TokenizerFamily, TokenizerId, TrainedFrame,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[cfg(feature = "catalog")]
mod publish;

pub const SCHEMA_MAJOR: u32 = 1;
const REQUEST_RULE: &str = "provider-events-v2-cohere";
const PREVIOUS_REQUEST_RULE: &str = "provider-events-v2";
// Bump MEDIA_RULE when formula results change or a new media variant goes on the wire.
const MEDIA_RULE: &str = "media-v2-cohere";
const PREVIOUS_MEDIA_RULE: &str = "media-v2";
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_RECORDS: usize = 16_384;
const MAX_ID_BYTES: usize = 512;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub schema_major: u32,
    pub version: u32,
    pub request_rule: String,
    pub media_rule: String,
    pub fits: Vec<Fit>,
    pub tokenizers: Vec<Tokenizer>,
    pub models: Vec<TextRule>,
    pub images: Vec<Media<ImageFormula>>,
    pub audio: Vec<Media<AudioFormula>>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Fit {
    pub id: String,
    pub contract: String,
    pub source_sha256: String,
    pub training: Training,
    pub bits: [u32; 23],
    pub coefficients_sha256: String,
}

impl Fit {
    /// SHA-256 over the 92 little-endian binary32 bytes, independent of JSON formatting.
    pub fn digest(bits: &[u32; 23]) -> String {
        let mut hash = Sha256::new();
        for value in bits {
            hash.update(value.to_le_bytes());
        }
        format!("{:x}", hash.finalize())
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Training {
    RawText {
        source: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        counts_sha256: Option<String>,
    },
    SingleUserRequest {
        model: String,
        trained: TrainedFrame,
    },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tokenizer {
    pub id: String,
    pub family: TokenizerFamily,
    pub assignment: Assignment,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Assignment {
    Unsupported,
    Disabled,
    RawText {
        fit: String,
        /// Cross-tokenizer reuse requires the publisher's matching corpus digest.
        #[serde(skip_serializing_if = "Option::is_none")]
        matching_raw_counts: Option<String>,
    },
    SingleUserRequest {
        fit: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchReason {
    Imported,
    Fingerprint,
    BaseModel,
    ModelConfig,
    MatchingRawCounts,
    ExactOnly,
    Explicit,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TextRule {
    pub id: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub prefix: bool,
    pub tokenizer: String,
    pub reason: MatchReason,
    pub exact: Exact,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub framing: Option<TargetFrame>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_frame: Option<crate::RawFrame>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<Provider>,
}

/// Never turn a checkpoint into a built-in encoder based on weight reuse.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Exact {
    Unsupported,
    BuiltIn { encoding: String },
    Checkpoint { sha256: String },
    ExternalEncoding { encoding: String },
}

/// A provider with an endpoint that counts the input tokens of a request.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CountProvider {
    Anthropic,
    OpenAi,
}

/// The provider endpoint and measured overhead published for an exact model ID.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Provider {
    pub provider: CountProvider,
    pub single_message_overhead: Option<u16>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Media<F> {
    pub id: String,
    pub formula: F,
    pub models: Vec<String>,
    pub prefixes: Vec<String>,
}

impl<F> Media<F> {
    fn records(&self) -> usize {
        1 + self.models.len() + self.prefixes.len()
    }
}

#[derive(Debug)]
pub struct Rules<T> {
    models: BTreeMap<String, T>,
    prefixes: BTreeMap<String, T>,
}

impl<T> Rules<T> {
    fn is_empty(&self) -> bool {
        self.models.is_empty() && self.prefixes.is_empty()
    }

    fn new() -> Self {
        Self {
            models: BTreeMap::new(),
            prefixes: BTreeMap::new(),
        }
    }

    fn insert(&mut self, id: String, prefix: bool, value: T) -> Result<(), String> {
        let rules = if prefix {
            &mut self.prefixes
        } else {
            &mut self.models
        };
        if !valid_model(&id) || rules.contains_key(&id) {
            return Err(format!("invalid or duplicate rule {id:?}"));
        }
        rules.insert(id, value);
        Ok(())
    }

    pub fn lookup(&self, id: &str) -> Option<&T> {
        self.models.get(id).or_else(|| {
            crate::boundary::longest_prefix(id, self.prefixes.iter()).map(|(_, value)| value)
        })
    }

    /// Convert resolved selections to runtime bindings once per rule.
    pub fn map<U>(self, mut bind: impl FnMut(T) -> U) -> Rules<U> {
        Rules {
            models: self
                .models
                .into_iter()
                .map(|(id, value)| (id, bind(value)))
                .collect(),
            prefixes: self
                .prefixes
                .into_iter()
                .map(|(id, value)| (id, bind(value)))
                .collect(),
        }
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.models.keys().map(String::as_str)
    }
}

#[derive(Debug)]
pub struct Catalog {
    pub version: u32,
    pub fits: BTreeMap<String, Fit>,
    pub text: Rules<Selection>,
    pub images: Rules<ImageFormula>,
    pub audio: Rules<AudioFormula>,
}

#[derive(Debug)]
pub struct Selection {
    pub tokenizer: Arc<Tokenizer>,
    pub rule: TextRule,
}

impl Exact {
    /// Check a checkpoint supplied by the host before handing it to a local decoder.
    pub fn verifies_checkpoint(&self, bytes: &[u8]) -> bool {
        matches!(self, Self::Checkpoint { sha256 } if *sha256 == format!("{:x}", Sha256::digest(bytes)))
    }
}

pub(crate) fn hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

fn valid_model(value: &str) -> bool {
    value.len() <= MAX_ID_BYTES && ModelId::new(value).is_some()
}

fn media<F: Copy>(
    entries: Vec<Media<F>>,
    valid: impl Fn(&str) -> bool,
) -> Result<Rules<F>, String> {
    let mut ids = BTreeSet::new();
    let mut rules = Rules::new();
    for entry in entries {
        if entry.id.len() > MAX_ID_BYTES || !valid(&entry.id) || !ids.insert(entry.id) {
            return Err("invalid or duplicate media spec".into());
        }
        for id in entry.models {
            rules.insert(id, false, entry.formula)?;
        }
        for id in entry.prefixes {
            rules.insert(id, true, entry.formula)?;
        }
    }
    Ok(rules)
}

impl Snapshot {
    pub fn decode(json: &str) -> Result<Self, String> {
        if json.len() > MAX_BYTES {
            return Err("snapshot too large".into());
        }
        serde_json::from_str(json).map_err(|error| error.to_string())
    }

    pub fn validate(self) -> Result<Catalog, String> {
        if self.schema_major != SCHEMA_MAJOR
            || self.version == 0
            || !matches!(
                self.request_rule.as_str(),
                REQUEST_RULE | PREVIOUS_REQUEST_RULE
            )
            || !matches!(self.media_rule.as_str(), MEDIA_RULE | PREVIOUS_MEDIA_RULE)
        {
            return Err("unsupported schema, version or counting rules".into());
        }
        let records = self.models.len()
            + self.tokenizers.len()
            + self.fits.len()
            + self.images.iter().map(Media::records).sum::<usize>()
            + self.audio.iter().map(Media::records).sum::<usize>();
        if records == 0 || records > MAX_RECORDS {
            return Err("invalid record count".into());
        }
        let mut fits = BTreeMap::new();
        for fit in self.fits {
            let valid_training = match &fit.training {
                Training::RawText {
                    source,
                    counts_sha256,
                } => valid_model(source) && counts_sha256.as_deref().is_none_or(|s| hex(s, 64)),
                Training::SingleUserRequest { model, trained } => {
                    valid_model(model) && trained.0.is_valid()
                }
            };
            if fit.id.len() > MAX_ID_BYTES
                || EstimatorId::new(&fit.id).is_none()
                || !hex(&fit.source_sha256, 64)
                || fit.coefficients_sha256 != Fit::digest(&fit.bits)
                || !valid_training
                || fits.contains_key(&fit.id)
            {
                return Err(format!("invalid or duplicate fit {:?}", fit.id));
            }
            fits.insert(fit.id.clone(), fit);
        }
        let mut tokenizers = BTreeMap::new();
        for tokenizer in self.tokenizers {
            let id = &tokenizer.id;
            let compatible = match &tokenizer.assignment {
                Assignment::RawText {
                    fit,
                    matching_raw_counts,
                } => match fits.get(fit).map(|f| &f.training) {
                    Some(Training::RawText { counts_sha256, .. }) if id != fit => {
                        matching_raw_counts.is_some() && matching_raw_counts == counts_sha256
                    }
                    Some(Training::RawText { .. }) => matching_raw_counts.is_none(),
                    _ => false,
                },
                Assignment::SingleUserRequest { fit } => {
                    id == fit
                        && matches!(
                            fits.get(fit).map(|f| &f.training),
                            Some(Training::SingleUserRequest { .. })
                        )
                }
                Assignment::Unsupported | Assignment::Disabled => true,
            };
            if id.len() > MAX_ID_BYTES
                || TokenizerId::new(id).is_none()
                || !compatible
                || tokenizers.contains_key(id)
            {
                return Err(format!("invalid tokenizer or fit assignment {id:?}"));
            }
            tokenizers.insert(id.clone(), Arc::new(tokenizer));
        }
        let mut text = Rules::new();
        for rule in self.models {
            let tokenizer = tokenizers
                .get(&rule.tokenizer)
                .ok_or_else(|| format!("unknown tokenizer {:?}", rule.tokenizer))?;
            let request = matches!(tokenizer.assignment, Assignment::SingleUserRequest { .. });
            let exact = match &rule.exact {
                Exact::Unsupported => true,
                Exact::Checkpoint { sha256 } => hex(sha256, 64),
                Exact::ExternalEncoding { encoding } => {
                    encoding.len() <= MAX_ID_BYTES && TokenizerId::new(encoding).is_some()
                }
                Exact::BuiltIn { encoding } => {
                    encoding == &rule.tokenizer && tokenizer.family == TokenizerFamily::Bpe
                }
            };
            let valid_reason = match rule.reason {
                MatchReason::MatchingRawCounts => {
                    matches!(tokenizer.assignment, Assignment::RawText { .. })
                        && !matches!(rule.exact, Exact::BuiltIn { .. })
                }
                MatchReason::ExactOnly => matches!(
                    tokenizer.assignment,
                    Assignment::Unsupported | Assignment::Disabled
                ),
                _ => true,
            };
            if !valid_reason
                || !exact
                || request != rule.framing.is_some()
                || rule.framing.is_some_and(|f| !f.is_valid())
                || rule.raw_frame.is_some_and(|frame| {
                    request
                        || rule.prefix
                        || !frame.is_valid()
                        || (self.request_rule == PREVIOUS_REQUEST_RULE
                            && matches!(frame, crate::RawFrame::Cohere { .. }))
                })
                || (rule.prefix && rule.provider.is_some())
            {
                return Err(format!("invalid capabilities for {:?}", rule.id));
            }
            text.insert(
                rule.id.clone(),
                rule.prefix,
                Selection {
                    tokenizer: tokenizer.clone(),
                    rule,
                },
            )?;
        }
        // Training IDs describe historical labels. Current model rules can move
        // to another tokenizer while siblings still use the original fit.
        if self.media_rule == PREVIOUS_MEDIA_RULE
            && self.images.iter().any(|entry| {
                matches!(
                    entry.formula,
                    ImageFormula::SmartResize {
                        small_side: crate::SmallSide::Cohere,
                        ..
                    } | ImageFormula::CohereVision { .. }
                )
            })
        {
            return Err("unsupported Cohere image rule".into());
        }
        let images = media(self.images, |name| ImageSpecId::new(name).is_some())?;
        let audio = media(self.audio, |name| AudioSpecId::new(name).is_some())?;
        if text.is_empty() && images.is_empty() && audio.is_empty() {
            return Err("empty catalog".into());
        }
        Ok(Catalog {
            version: self.version,
            fits,
            text,
            images,
            audio,
        })
    }
}
