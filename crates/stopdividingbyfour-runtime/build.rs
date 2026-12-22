//! Generates the tokenizer table from the registry, `crates/stopdividingbyfour-registry/tokenizers/`.
//! `STOPDIVIDINGBYFOUR_REGISTRY_DIR` overrides the directory (training builds staged candidates with it).
//!
//! - `<name>/tokenizer.toml`: hand-written, the tokenizer's pinned source.
//! - `<name>/generated/model.toml`: written by the trainer. The source pin it was trained
//!   against and one linear weight per feature, keyed by feature name.
//!
//! The build fails unless every registered tokenizer was trained against its currently pinned
//! source and has a weight for exactly the current features.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use stopdividingbyfour_core::FEATURE_NAMES;
use stopdividingbyfour_registry::{
    AudioCatalog, AudioFormula, EstimatorAssignment, Framing, ImageCatalog, ImageFormula,
    LabelSource, ModelCatalog, ModelId, ModelResolver, PatchLimits, Registry, Source, VideoCatalog,
    VideoFormula,
};
use toml::{Table, Value};

/// `STOPDIVIDINGBYFOUR_*` overrides for the build.
#[derive(Deserialize)]
struct Env {
    registry_dir: Option<PathBuf>,
}

/// What the runtime was built with. Data is embedded only for what is switched on.
struct Options<'a> {
    /// Embed the estimator weights.
    estimate: bool,
    /// Record which tokenizers have an exact encoder.
    exact: bool,
    /// Whether a registered tokenizer is compiled in.
    include: &'a dyn Fn(&str) -> bool,
}

/// The exact encoder for a registry source, as a variant of the runtime's `exact::Encoding`.
fn exact_encoding(source: &Source) -> Option<&'static str> {
    match source {
        Source::Tiktoken { encoding, .. } if encoding == "cl100k_base" => Some("Cl100kBase"),
        Source::Tiktoken { encoding, .. } if encoding == "o200k_base" => Some("O200kBase"),
        _ => None,
    }
}

/// Generate the embedded model table for the runtime build script.
fn generate(target: &Path, options: &Options) {
    println!("cargo::rerun-if-env-changed=STOPDIVIDINGBYFOUR_REGISTRY_DIR");
    let env: Env = envy::prefixed("STOPDIVIDINGBYFOUR_")
        .from_env()
        .unwrap_or_else(|e| panic!("STOPDIVIDINGBYFOUR_*: {e}"));
    let registry = env
        .registry_dir
        .unwrap_or_else(|| Registry::bundled_dir().to_owned());
    let registry =
        fs::canonicalize(&registry).unwrap_or_else(|e| panic!("{}: {e}", registry.display()));
    // Tests compare each tokenizer with the golden estimates stored next to its data.
    println!(
        "cargo::rustc-env=STOPDIVIDINGBYFOUR_RESOLVED_REGISTRY_DIR={}",
        registry.display()
    );

    println!("cargo::rerun-if-changed={}", registry.display());
    let tokenizers =
        Registry::read(&registry).unwrap_or_else(|e| panic!("{}: {e}", registry.display()));

    let families = ModelCatalog::bundled_dir();
    println!("cargo::rerun-if-changed={}", families.display());
    for kind in fs::read_dir(families).unwrap_or_else(|e| panic!("{}: {e}", families.display())) {
        let kind = kind.unwrap().path();
        if !kind.is_dir() {
            continue;
        }
        println!("cargo::rerun-if-changed={}", kind.display());
        for entry in fs::read_dir(&kind).unwrap_or_else(|e| panic!("{}: {e}", kind.display())) {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|ext| ext == "toml") {
                println!("cargo::rerun-if-changed={}", path.display());
            }
        }
    }
    let catalog =
        ModelCatalog::read(families).unwrap_or_else(|e| panic!("{}: {e}", families.display()));
    catalog.validate_estimators(&tokenizers).unwrap();

    let mut out = String::new();
    let mut manifests = Vec::new();
    let mut encoders = Vec::new();
    let mut requests = Vec::new();
    let mut fits = Vec::new();
    let mut specs = BTreeMap::new();
    let mut runnable = BTreeSet::new();
    for (i, entry) in tokenizers.entries().iter().enumerate() {
        println!(
            "cargo::rerun-if-changed={}",
            entry.manifest_path().display()
        );
        let name = entry.id().as_str();
        if !(options.include)(name) {
            continue;
        }
        if let Some(encoding) = exact_encoding(&entry.source) {
            encoders.push(format!("({name:?}, crate::exact::Encoding::{encoding})"));
        }
        let request = entry.request_model();
        let exact = match exact_encoding(&entry.source) {
            _ if !options.exact => String::new(),
            Some(encoding) => format!(", exact: Some(crate::exact::Encoding::{encoding})"),
            None => ", exact: None".to_string(),
        };
        let identity = format!(
            "id: crate::TokenizerId::new({name:?}).unwrap(), family: crate::TokenizerFamily::{:?}",
            entry.family
        );
        if !options.estimate {
            if request.is_none() {
                runnable.insert(name);
                specs.insert(
                    name,
                    format!("crate::TextTokenizer {{ {identity}{exact} }}"),
                );
            }
            continue;
        }
        let assigned = catalog.get(name).is_some_and(|family| {
            family
                .estimator
                .as_ref()
                .is_some_and(|policy| policy.id == name)
        });
        if assigned {
            runnable.insert(name);
        }
        // A disabled tokenizer can still supply weights to another active assignment.
        if !assigned
            && !catalog.entries().any(|family| {
                catalog
                    .estimator(family.id())
                    .is_some_and(|id| id.as_str() == name)
            })
        {
            continue;
        }
        manifests.push(format!(
            "({name:?}, include_str!({:?}))",
            entry.manifest_path()
        ));
        let path = entry.model_path();
        assert!(
            path.is_file(),
            "tokenizer {name} is registered but has no trained data at {}; run `cargo run -p stopdividingbyfour-train -- tokenizer {name}`",
            path.display()
        );
        println!("cargo::rerun-if-changed={}", path.display());
        let values = entry
            .read_weights(
                stopdividingbyfour_core::LinearV1Weights::CONTRACT,
                &FEATURE_NAMES,
            )
            .unwrap_or_else(|message| panic!("{}: {message}", path.display()));
        let weights = stopdividingbyfour_core::LinearV1Weights::new(values)
            .expect("validated finite weights");
        fits.push(stopdividingbyfour_registry::snapshot::Fit::from_entry(
            &catalog,
            entry,
            stopdividingbyfour_core::LinearV1Weights::CONTRACT,
            weights.bits(),
        ));
        let bits: Vec<String> = weights
            .iter()
            .map(|v| format!("f32::from_bits({:#x})", v.to_bits()))
            .collect();
        if let Some(model) = request {
            let model = model.as_str();
            let trained = entry.trained_frame().unwrap().0;
            let source = entry.source.sha256();
            let baseline = format_framing(trained);
            requests.push((name, model, format!(
                "crate::SingleUserEstimator {{ id: crate::ModelId::new({model:?}).unwrap(), family: crate::TokenizerFamily::{:?}, source_sha256: {source:?}, trained: crate::TrainedFrame({baseline}), weights: crate::LinearV1Weights::new([{}]).unwrap() }}",
                entry.family, bits.join(", ")
            )));
            continue;
        }
        writeln!(
            out,
            "static SPEC{i}: crate::Spec = crate::Spec {{ id: crate::EstimatorId::new({name:?}).unwrap(), \
             weights: crate::LinearV1Weights::new([{}]).unwrap() }};",
            bits.join(", ")
        )
        .unwrap();
        if assigned {
            specs.insert(
                name,
                format!("crate::TextTokenizer {{ {identity}, model: &SPEC{i}{exact} }}"),
            );
        }
    }
    writeln!(
        out,
        "pub static TRAINING_MANIFESTS: &[(&str,&str)] = &[{}];",
        manifests.join(", ")
    )
    .unwrap();
    if options.exact {
        writeln!(
            out,
            "pub static ENCODERS: &[(&str, crate::exact::Encoding)] = &[{}];",
            encoders.join(", ")
        )
        .unwrap();
    }
    // A shared estimator never supplies the other tokenizer's exact encoder.
    if options.estimate {
        for family in catalog.entries() {
            let Some(estimator) = catalog.estimator(family.id()) else {
                continue;
            };
            let name = family.id().as_str();
            if estimator.as_str() == name {
                continue;
            }
            let Some(i) = tokenizers
                .entries()
                .iter()
                .position(|e| e.id().as_str() == estimator.as_str())
            else {
                continue;
            };
            if !(options.include)(estimator.as_str()) {
                continue;
            }
            runnable.insert(name);
            let exact = if options.exact { ", exact: None" } else { "" };
            specs.insert(name, format!(
                "crate::TextTokenizer {{ id: crate::TokenizerId::new({name:?}).unwrap(), family: crate::TokenizerFamily::{:?}, model: &SPEC{i}{exact} }}", family.family()
            ));
        }
    }
    if options.estimate {
        requests.sort_unstable_by_key(|&(_, model, _)| model);
        let specs: Vec<_> = requests.iter().map(|(_, _, spec)| spec.as_str()).collect();
        writeln!(
            out,
            "pub static REQUESTS: [crate::SingleUserEstimator; {}] = [{}];",
            specs.len(),
            specs.join(", ")
        )
        .unwrap();
    }
    writeln!(
        out,
        "pub static TOKENIZERS: [crate::TextTokenizer; {}] = [{}];",
        specs.len(),
        specs.into_values().collect::<Vec<_>>().join(", ")
    )
    .unwrap();

    if options.estimate {
        // Only active provider assignments can expose the immutable training weights.
        let mut models = BTreeMap::new();
        for (i, &(tokenizer, _, _)) in requests.iter().enumerate() {
            let family = catalog.models().filter(|(_, id)| {
                catalog
                    .get(id.as_str())
                    .and_then(|e| e.estimator.as_ref())
                    .is_some_and(|policy| policy.id == tokenizer)
            });
            for model in family.map(|(model, _)| model) {
                models.insert(model, i);
            }
        }
        // Models share one static per distinct framing.
        let mut framings: Vec<Framing> = Vec::new();
        let mut framing = |value: Option<Framing>| {
            let framing = value.unwrap_or(Framing::NONE);
            let i = framings.iter().position(|f| *f == framing);
            i.unwrap_or_else(|| {
                framings.push(framing);
                framings.len() - 1
            })
        };
        let models: Vec<String> = models
            .iter()
            .map(|(model, i)| {
                format!(
                    "crate::RequestModel {{ id: crate::ModelId::new({model:?}).unwrap(), estimator: REQUESTS[{i}], framing: &FRAMINGS[{}] }}",
                    framing(catalog.framing(model)),
                )
            })
            .collect();
        let framings: Vec<String> = framings
            .into_iter()
            .map(|f| format!("crate::TargetFrame({})", format_framing(f)))
            .collect();
        writeln!(
            out,
            "#[allow(dead_code)] static FRAMINGS: [crate::TargetFrame; {}] = [{}];",
            framings.len(),
            framings.join(", ")
        )
        .unwrap();
        writeln!(
            out,
            "pub static REQUEST_MODELS: [crate::RequestModel; {}] = [{}];",
            models.len(),
            models.join(", ")
        )
        .unwrap();
    }
    if options.exact {
        // Exact counting remains available even when raw estimation was disabled.
        for entry in tokenizers.entries() {
            if (options.include)(entry.id().as_str()) && exact_encoding(&entry.source).is_some() {
                runnable.insert(entry.id().as_str());
            }
        }
    }
    let excluded: Vec<_> = catalog
        .models()
        .filter(|(name, id)| {
            runnable.contains(id.as_str()) && !catalog.allows_exact(ModelId::new(name).unwrap())
        })
        .map(|(name, _)| name)
        .collect();
    let excluded_prefixes: Vec<_> = catalog
        .prefixes()
        .filter(|(prefix, id)| {
            runnable.contains(id.as_str()) && !catalog.prefix_allows_exact(prefix)
        })
        .map(|(prefix, _)| prefix)
        .collect();
    writeln!(out, "pub static WITHOUT_ENCODER: &[&str] = &{excluded:?};").unwrap();
    writeln!(
        out,
        "pub static WITHOUT_ENCODER_PREFIXES: &[&str] = &{excluded_prefixes:?};"
    )
    .unwrap();
    // Strict lookups retain a disabled ID only when it blocks a runnable prefix.
    let covered = |name: &str| {
        catalog.prefixes().any(|(prefix, id)| {
            prefix != name && name.starts_with(prefix) && runnable.contains(id.as_str())
        })
    };
    if options.estimate {
        write_estimator_catalog(
            target,
            &catalog,
            &runnable,
            covered,
            &excluded,
            &excluded_prefixes,
        );
    }
    // Best-effort estimation also needs to distinguish a missing estimator from
    // an unknown model. Keep those rules separate from the strict lookup tables.
    let mut write_rules = |name: &str, rules: Vec<(&str, &str)>| {
        let (enabled, missing): (Vec<_>, Vec<_>) = rules
            .into_iter()
            .partition(|(model, id)| runnable.contains(id) || covered(model));
        writeln!(out, "pub static {name}: &[(&str, &str)] = &{enabled:?};").unwrap();
        if options.estimate {
            writeln!(
                out,
                "pub static MISSING_{name}: &[(&str, &str)] = &{missing:?};"
            )
            .unwrap();
        }
    };
    write_rules(
        "MODELS",
        catalog
            .models()
            .map(|(model, id)| (model, id.as_str()))
            .collect(),
    );
    write_rules(
        "PREFIXES",
        catalog
            .prefixes()
            .map(|(prefix, id)| (prefix, id.as_str()))
            .collect(),
    );

    // Image specs & model rules
    let image_dir = ImageCatalog::bundled_dir();
    emit_dir_reruns(image_dir);
    let image_catalog =
        ImageCatalog::read(image_dir).unwrap_or_else(|e| panic!("{}: {e}", image_dir.display()));
    let image_specs: Vec<String> = image_catalog
        .entries()
        .map(|entry| {
            format!(
                "crate::ImageSpec {{ id: crate::ImageSpecId::new({:?}).unwrap(), formula: {} }}",
                entry.id().as_str(),
                format_image_formula(entry.formula)
            )
        })
        .collect();
    let image_models: Vec<String> = image_catalog
        .models()
        .map(|(model, id)| format!("({model:?}, {:?})", id.as_str()))
        .collect();
    let image_prefixes: Vec<String> = image_catalog
        .prefixes()
        .map(|(prefix, id)| format!("({prefix:?}, {:?})", id.as_str()))
        .collect();
    writeln!(
        out,
        "pub static IMAGE_SPECS: [crate::ImageSpec<'static>; {}] = [{}];",
        image_specs.len(),
        image_specs.join(", ")
    )
    .unwrap();
    writeln!(
        out,
        "pub static IMAGE_MODELS: [(&str, &str); {}] = [{}];",
        image_models.len(),
        image_models.join(", ")
    )
    .unwrap();
    writeln!(
        out,
        "pub static IMAGE_PREFIXES: [(&str, &str); {}] = [{}];",
        image_prefixes.len(),
        image_prefixes.join(", ")
    )
    .unwrap();

    // Audio specs & model rules
    let audio_dir = AudioCatalog::bundled_dir();
    emit_dir_reruns(audio_dir);
    let audio_catalog =
        AudioCatalog::read(audio_dir).unwrap_or_else(|e| panic!("{}: {e}", audio_dir.display()));
    let audio_specs: Vec<String> = audio_catalog
        .entries()
        .map(|entry| {
            format!(
                "crate::AudioSpec {{ id: crate::AudioSpecId::new({:?}).unwrap(), formula: {} }}",
                entry.id().as_str(),
                format_audio_formula(entry.formula)
            )
        })
        .collect();
    let audio_models: Vec<String> = audio_catalog
        .models()
        .map(|(model, id)| format!("({model:?}, {:?})", id.as_str()))
        .collect();
    let audio_prefixes: Vec<String> = audio_catalog
        .prefixes()
        .map(|(prefix, id)| format!("({prefix:?}, {:?})", id.as_str()))
        .collect();
    writeln!(
        out,
        "pub static AUDIO_SPECS: [crate::AudioSpec<'static>; {}] = [{}];",
        audio_specs.len(),
        audio_specs.join(", ")
    )
    .unwrap();
    writeln!(
        out,
        "pub static AUDIO_MODELS: [(&str, &str); {}] = [{}];",
        audio_models.len(),
        audio_models.join(", ")
    )
    .unwrap();
    writeln!(
        out,
        "pub static AUDIO_PREFIXES: [(&str, &str); {}] = [{}];",
        audio_prefixes.len(),
        audio_prefixes.join(", ")
    )
    .unwrap();

    // Video specs & model rules
    let video_dir = VideoCatalog::bundled_dir();
    emit_dir_reruns(video_dir);
    let video_catalog =
        VideoCatalog::read(video_dir).unwrap_or_else(|e| panic!("{}: {e}", video_dir.display()));
    let video_specs: Vec<String> = video_catalog
        .entries()
        .map(|entry| {
            format!(
                "crate::VideoSpec {{ id: crate::VideoSpecId::new({:?}).unwrap(), formula: {} }}",
                entry.id().as_str(),
                format_video_formula(entry.formula)
            )
        })
        .collect();
    let video_models: Vec<String> = video_catalog
        .models()
        .map(|(model, id)| format!("({model:?}, {:?})", id.as_str()))
        .collect();
    let video_prefixes: Vec<String> = video_catalog
        .prefixes()
        .map(|(prefix, id)| format!("({prefix:?}, {:?})", id.as_str()))
        .collect();
    writeln!(
        out,
        "pub static VIDEO_SPECS: [crate::VideoSpec<'static>; {}] = [{}];",
        video_specs.len(),
        video_specs.join(", ")
    )
    .unwrap();
    writeln!(
        out,
        "pub static VIDEO_MODELS: [(&str, &str); {}] = [{}];",
        video_models.len(),
        video_models.join(", ")
    )
    .unwrap();
    writeln!(
        out,
        "pub static VIDEO_PREFIXES: [(&str, &str); {}] = [{}];",
        video_prefixes.len(),
        video_prefixes.join(", ")
    )
    .unwrap();

    if options.estimate && std::env::var_os("CARGO_FEATURE_ALL_TOKENIZERS").is_some() {
        let json = stopdividingbyfour_registry::snapshot::Snapshot::bundled(
            &catalog,
            fits,
            &image_catalog,
            &audio_catalog,
        );
        fs::write(target.with_file_name("snapshot.json"), json).unwrap();
    }
    fs::write(target, out).unwrap();
}

fn emit_dir_reruns(dir: &Path) {
    println!("cargo::rerun-if-changed={}", dir.display());
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "toml") {
            println!("cargo::rerun-if-changed={}", path.display());
        }
    }
}

fn format_image_formula(formula: ImageFormula) -> String {
    match formula {
        ImageFormula::OpenAiTile {
            low_tokens,
            base_tokens,
            tile_tokens,
            max_dim,
            short_side,
            tile_size,
        } => format!(
            "crate::ImageFormula::OpenAiTile {{ low_tokens: {low_tokens}, base_tokens: {base_tokens}, tile_tokens: {tile_tokens}, max_dim: core::num::NonZeroU32::new({max_dim}).unwrap(), short_side: core::num::NonZeroU32::new({short_side}).unwrap(), tile_size: core::num::NonZeroU32::new({tile_size}).unwrap() }}"
        ),
        ImageFormula::Patch {
            patch_size,
            multiplier_num,
            multiplier_den,
            low,
            high,
            auto,
        } => format!(
            "crate::ImageFormula::Patch {{ patch_size: core::num::NonZeroU32::new({patch_size}).unwrap(), multiplier_num: {multiplier_num}, multiplier_den: core::num::NonZeroU32::new({multiplier_den}).unwrap(), low: {}, high: {}, auto: {} }}",
            format_patch_limits(low),
            format_patch_limits(high),
            format_patch_limits(auto),
        ),
        ImageFormula::AnthropicPatch {
            patch_size,
            max_edge,
            max_patches,
        } => format!(
            "crate::ImageFormula::AnthropicPatch {{ patch_size: core::num::NonZeroU32::new({patch_size}).unwrap(), max_edge: core::num::NonZeroU32::new({max_edge}).unwrap(), max_patches: core::num::NonZeroU32::new({max_patches}).unwrap() }}"
        ),
        ImageFormula::SmartResize {
            patch_size,
            min_patches,
            max_patches,
            small_side,
            row_tokens,
            boundary_tokens,
        } => format!(
            "crate::ImageFormula::SmartResize {{ patch_size: core::num::NonZeroU32::new({patch_size}).unwrap(), min_patches: core::num::NonZeroU32::new({min_patches}).unwrap(), max_patches: core::num::NonZeroU32::new({max_patches}).unwrap(), small_side: crate::SmallSide::{small_side:?}, row_tokens: {row_tokens}, boundary_tokens: {boundary_tokens} }}"
        ),
        ImageFormula::Inkling { patch_size } => format!(
            "crate::ImageFormula::Inkling {{ patch_size: core::num::NonZeroU32::new({patch_size}).unwrap() }}"
        ),
        ImageFormula::DeepSeekV41 { min_pixels, low_max_dim } => format!(
            "crate::ImageFormula::DeepSeekV41 {{ min_pixels: core::num::NonZeroU32::new({min_pixels}).unwrap(), low_max_dim: {} }}",
            format_limit(low_max_dim)
        ),
        ImageFormula::NemotronGrid { patch_size, min_patches, max_patches } => format!(
            "crate::ImageFormula::NemotronGrid {{ patch_size: core::num::NonZeroU32::new({patch_size}).unwrap(), min_patches: core::num::NonZeroU32::new({min_patches}).unwrap(), max_patches: core::num::NonZeroU32::new({max_patches}).unwrap() }}"
        ),
        ImageFormula::Phi4Tile { tile_size, max_tiles, patch_size } => format!(
            "crate::ImageFormula::Phi4Tile {{ tile_size: core::num::NonZeroU32::new({tile_size}).unwrap(), max_tiles: core::num::NonZeroU8::new({max_tiles}).unwrap(), patch_size: core::num::NonZeroU32::new({patch_size}).unwrap() }}"
        ),
        ImageFormula::AspectTile { tile_size, max_tiles, tile_tokens } => format!(
            "crate::ImageFormula::AspectTile {{ tile_size: core::num::NonZeroU32::new({tile_size}).unwrap(), max_tiles: core::num::NonZeroU8::new({max_tiles}).unwrap(), tile_tokens: core::num::NonZeroU32::new({tile_tokens}).unwrap() }}"
        ),
        ImageFormula::LiquidTile { patch_size, min_patches, max_patches, tile_size, max_tiles } => format!(
            "crate::ImageFormula::LiquidTile {{ patch_size: core::num::NonZeroU32::new({patch_size}).unwrap(), min_patches: core::num::NonZeroU32::new({min_patches}).unwrap(), max_patches: core::num::NonZeroU32::new({max_patches}).unwrap(), tile_size: core::num::NonZeroU32::new({tile_size}).unwrap(), max_tiles: core::num::NonZeroU8::new({max_tiles}).unwrap() }}"
        ),
        ImageFormula::GeminiCrop { max_dim, small_threshold, min_crop, max_crop, crop_tokens } => format!(
            "crate::ImageFormula::GeminiCrop {{ max_dim: core::num::NonZeroU32::new({max_dim}).unwrap(), small_threshold: core::num::NonZeroU32::new({small_threshold}).unwrap(), min_crop: core::num::NonZeroU32::new({min_crop}).unwrap(), max_crop: core::num::NonZeroU32::new({max_crop}).unwrap(), crop_tokens: core::num::NonZeroU32::new({crop_tokens}).unwrap() }}"
        ),
        ImageFormula::MoonVit {
            patch_size,
            max_edge,
            max_patches,
        } => format!(
            "crate::ImageFormula::MoonVit {{ patch_size: core::num::NonZeroU32::new({patch_size}).unwrap(), max_edge: core::num::NonZeroU32::new({max_edge}).unwrap(), max_patches: core::num::NonZeroU32::new({max_patches}).unwrap() }}"
        ),
        ImageFormula::BudgetGrid {
            patch_size,
            max_patches,
        } => format!(
            "crate::ImageFormula::BudgetGrid {{ patch_size: core::num::NonZeroU32::new({patch_size}).unwrap(), max_patches: core::num::NonZeroU32::new({max_patches}).unwrap() }}"
        ),
        ImageFormula::GeminiTile {
            small_threshold,
            small_tokens,
            tile_size,
            tile_tokens,
        } => format!(
            "crate::ImageFormula::GeminiTile {{ small_threshold: {small_threshold}, small_tokens: {small_tokens}, tile_size: core::num::NonZeroU32::new({tile_size}).unwrap(), tile_tokens: {tile_tokens} }}"
        ),
        ImageFormula::CohereTile { auto_threshold, max_dim, short_side, tile_size, tile_tokens } => format!(
            "crate::ImageFormula::CohereTile {{ auto_threshold: core::num::NonZeroU32::new({auto_threshold}).unwrap(), max_dim: core::num::NonZeroU32::new({max_dim}).unwrap(), short_side: core::num::NonZeroU32::new({short_side}).unwrap(), tile_size: core::num::NonZeroU32::new({tile_size}).unwrap(), tile_tokens: core::num::NonZeroU32::new({tile_tokens}).unwrap() }}"
        ),
        ImageFormula::BestFitTile { tile_size, max_tiles, tile_tokens, boundary_tokens } => format!(
            "crate::ImageFormula::BestFitTile {{ tile_size: core::num::NonZeroU32::new({tile_size}).unwrap(), max_tiles: core::num::NonZeroU8::new({max_tiles}).unwrap(), tile_tokens: core::num::NonZeroU32::new({tile_tokens}).unwrap(), boundary_tokens: {boundary_tokens} }}"
        ),
        ImageFormula::PixelArea { min_pixels, max_pixels, pixels_per_token } => format!(
            "crate::ImageFormula::PixelArea {{ min_pixels: core::num::NonZeroU32::new({min_pixels}).unwrap(), max_pixels: core::num::NonZeroU32::new({max_pixels}).unwrap(), pixels_per_token: core::num::NonZeroU32::new({pixels_per_token}).unwrap() }}"
        ),
        ImageFormula::Fixed { tokens, low_tokens } => format!(
            "crate::ImageFormula::Fixed {{ tokens: {tokens}, low_tokens: {low_tokens} }}"
        ),
    }
}

fn format_framing(framing: Framing) -> String {
    // `Debug` prints the struct literals, without their paths.
    format!("{framing:?}")
        .replace("ToolFraming {", "crate::ToolFraming {")
        .replacen("Framing {", "crate::Framing {", 1)
}

fn format_limit(value: Option<NonZeroU32>) -> String {
    match value {
        Some(value) => format!("core::num::NonZeroU32::new({value})"),
        None => "None".to_owned(),
    }
}

fn format_patch_limits(limits: PatchLimits) -> String {
    format!(
        "crate::PatchLimits {{ max_dim: {}, max_patches: {} }}",
        format_limit(limits.max_dim),
        format_limit(limits.max_patches)
    )
}

fn format_video_formula(formula: VideoFormula) -> String {
    if let VideoFormula::Grid {
        side,
        temporal,
        row_separator,
    } = formula
    {
        return format!("crate::VideoFormula::Grid {{ side: core::num::NonZeroU32::new({side}).unwrap(), temporal: core::num::NonZeroU32::new({temporal}).unwrap(), row_separator: {row_separator} }}");
    }
    // Remaining variants contain only numeric and boolean literals.
    format!("crate::VideoFormula::{formula:?}")
}

fn format_audio_formula(formula: AudioFormula) -> String {
    match formula {
        AudioFormula::LinearRate {
            tokens_num,
            tokens_den_ms,
            min_tokens,
            overhead,
        } => format!(
            "crate::AudioFormula::LinearRate {{ tokens_num: {tokens_num}, tokens_den_ms: core::num::NonZeroU64::new({tokens_den_ms}).unwrap(), min_tokens: {min_tokens}, overhead: {overhead} }}"
        ),
        AudioFormula::Chunked {
            chunk_ms,
            tokens_per_chunk,
            overhead,
        } => format!(
            "crate::AudioFormula::Chunked {{ chunk_ms: core::num::NonZeroU64::new({chunk_ms}).unwrap(), tokens_per_chunk: {tokens_per_chunk}, overhead: {overhead} }}"
        ),
    }
}

// The WASM build ships this projection to the docs picker. Keep exact exclusions
// so a broader SDK prefix cannot accidentally enable an unassigned model.
fn write_estimator_catalog(
    target: &Path,
    catalog: &ModelCatalog,
    runnable: &BTreeSet<&str>,
    covered: impl Fn(&str) -> bool,
    excluded: &[&str],
    excluded_prefixes: &[&str],
) {
    let mut estimators = Table::new();
    for entry in catalog.entries() {
        let id = entry.id().as_str();
        let Some(policy) = entry.estimator.as_ref().filter(|_| runnable.contains(id)) else {
            continue;
        };
        let mut spec = Table::new();
        spec.insert("id".into(), Value::String(policy.id.clone()));
        let kind = match policy.scope {
            stopdividingbyfour_registry::Scope::RawText => match entry.label_source {
                Some(LabelSource::RawTextCounts { .. }) => "hosted-text",
                _ => "text",
            },
            stopdividingbyfour_registry::Scope::SingleUserRequest => {
                spec.insert("model".into(), Value::String(policy.train_on.clone()));
                "single-user"
            }
        };
        spec.insert("kind".into(), Value::String(kind.into()));
        estimators.insert(id.into(), Value::Table(spec));
    }
    let mut data = Table::new();
    for (key, entries) in [
        ("models", catalog.models().collect::<Vec<_>>()),
        ("prefixes", catalog.prefixes().collect::<Vec<_>>()),
    ] {
        let mut mappings = Table::new();
        for (name, id) in entries {
            if estimators.contains_key(id.as_str()) || covered(name) {
                mappings.insert(name.into(), Value::String(id.to_string()));
            }
        }
        data.insert(key.into(), Value::Table(mappings));
    }
    data.insert("withoutEncoder".into(), Value::try_from(excluded).unwrap());
    data.insert(
        "withoutEncoderPrefixes".into(),
        Value::try_from(excluded_prefixes).unwrap(),
    );
    data.insert("estimators".into(), Value::Table(estimators));
    fs::write(
        target.with_file_name("estimator-catalog.toml"),
        toml::to_string(&data).unwrap(),
    )
    .unwrap();
}

fn main() {
    let target = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("model.rs");
    let on = |feature: &str| {
        let name = feature.to_uppercase().replace('-', "_");
        std::env::var_os(format!("CARGO_FEATURE_{name}")).is_some()
    };
    let all = on("all-tokenizers");
    generate(
        &target,
        &Options {
            estimate: on("estimate"),
            exact: on("exact"),
            include: &|name| all || on(name),
        },
    );
}
