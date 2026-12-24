//! Prints how model IDs are counted, including what each one lacks.

use stopdividingbyfour_registry::{
    AudioCatalog, ImageCatalog, ModelCatalog, ModelId, ModelRegistry, ModelResolver, RawFrame,
    VideoCatalog,
};
use stopdividingbyfour_tokenizers::resolver::{self, ResolvedModel};

use crate::error::{all, Error, Result};

pub fn run(models: &[String]) -> Result<()> {
    let catalog = ModelCatalog::read(ModelCatalog::bundled_dir())?;
    let media = Media::read()?;
    let resolver = resolver::resolver(&catalog);
    let results = models.iter().map(|model| {
        let resolved = resolver
            .lookup(model)?
            .ok_or_else(|| Error::UnknownModel(model.clone()))?;
        println!(
            "{model}  {}",
            describe(&resolved, &catalog, &media.of(model))
        );
        Ok(())
    });
    all(results).map(drop)
}

struct Media {
    image: ImageCatalog,
    audio: AudioCatalog,
    video: VideoCatalog,
}

impl Media {
    fn read() -> Result<Self> {
        Ok(Self {
            image: ImageCatalog::read(ImageCatalog::bundled_dir())?,
            audio: AudioCatalog::read(AudioCatalog::bundled_dir())?,
            video: VideoCatalog::read(VideoCatalog::bundled_dir())?,
        })
    }

    /// The media types with a formula for `model`.
    fn of(&self, model: &str) -> Vec<&'static str> {
        let Some(model) = ModelId::new(model) else {
            return vec![];
        };
        let kinds = [
            ("image", self.image.resolve(model).is_some()),
            ("audio", self.audio.resolve(model).is_some()),
            ("video", self.video.resolve(model).is_some()),
        ];
        let known = kinds.into_iter().filter(|(_, known)| *known);
        known.map(|(kind, _)| kind).collect()
    }
}

fn describe(resolved: &ResolvedModel, catalog: &ModelCatalog, media: &[&str]) -> String {
    let none = || "none".to_owned();
    let estimator = resolved.estimator.as_ref().map(|policy| {
        let donor = catalog.trained_on(&policy.id).map(|donor| donor.id());
        match donor.filter(|donor| donor.as_str() != policy.id) {
            Some(donor) => format!("{} (weights from {donor})", policy.id),
            None => policy.id.clone(),
        }
    });
    let framing = match (resolved.spec.framing(), resolved.spec.raw_frame()) {
        (Some(_), _) => "request",
        (None, Some(RawFrame::Mistral(_))) => "mistral",
        (None, Some(RawFrame::Grok(_))) => "grok",
        (None, Some(RawFrame::Anthropic(_))) => "anthropic",
        (None, Some(RawFrame::Cohere { .. })) => "cohere",
        (None, Some(RawFrame::OpenAi(_) | RawFrame::OpenAiChat { .. })) => "openai",
        (None, None) if resolved.api.is_some_and(|api| api.gemini_framing.is_some()) => "gemini",
        (None, None) => "none",
    };
    let api = resolved.api.map(|api| {
        let provider = format!("{:?}", api.provider).to_lowercase();
        match api.single_message_overhead {
            Some(_) => provider,
            None => format!("{provider} (overhead not measured)"),
        }
    });
    let media = if media.is_empty() {
        none()
    } else {
        media.join(",")
    };
    format!(
        "{}  estimator={}  framing={framing}  count_api={}  media={media}",
        resolved.tokenizer,
        estimator.unwrap_or_else(none),
        api.unwrap_or_else(none),
    )
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn an_unknown_id_does_not_hide_the_others() {
        let error = run(&["absent-a", "gpt-5", "absent-b"].map(String::from)).unwrap_err();
        assert!(matches!(error, Error::Several(errors) if errors.len() == 2));
    }

    #[rstest]
    #[case(
        "gemini-2.5-pro",
        "gemma3-sp  estimator=gemma3-sp (weights from gemma4-json)  framing=none  \
         count_api=none  media=image,audio,video"
    )]
    #[case(
        "claude-sonnet-5-5",
        "claude-4.7-5.x  estimator=claude-4.7-5.x  framing=request  count_api=anthropic  media=image"
    )]
    #[case(
        "gemini-3.8-flash",
        "gemini  estimator=none  framing=gemini  count_api=gemini  media=image,audio,video"
    )]
    #[case(
        "amazon.nova-2-lite-v1:0",
        "nova-2-lite  estimator=none  framing=none  count_api=none  media=image,video"
    )]
    fn missing_parts_are_named(#[case] model: &str, #[case] expected: &str) {
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        let local = resolver::Local(&catalog);
        let resolved = local.lookup(model).unwrap().unwrap();
        let media = Media::read().unwrap();
        assert_eq!(describe(&resolved, &catalog, &media.of(model)), expected);
    }
}
