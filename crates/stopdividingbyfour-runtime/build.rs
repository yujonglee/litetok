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
use std::num::{NonZeroU32, NonZeroU64, NonZeroU8};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use stopdividingbyfour_core::FEATURE_NAMES;
use stopdividingbyfour_registry::{
    AudioCatalog, AudioFormula, BuiltInEncoding, EstimatorAssignment, Framing, ImageCatalog,
    ImageFormula, ModelCatalog, ModelId, ModelResolver, PatchLimits, Registry, SmallSide, Source,
    VideoCatalog, VideoFormula,
};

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
fn exact_encoding(source: &Source) -> Option<BuiltInEncoding> {
    match source {
        Source::Tiktoken { encoding, .. } => BuiltInEncoding::from_name(encoding),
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
        let name = entry.id().as_str();
        if !(options.include)(name) {
            continue;
        }
        let encoding = exact_encoding(&entry.source);
        if let Some(encoding) = encoding {
            encoders.push(format!("({name:?}, crate::exact::Encoding::{encoding:?})"));
            // Exact counting remains available even when raw estimation was disabled.
            if options.exact {
                runnable.insert(name);
            }
        }
        let request = entry.request_model();
        let exact = match encoding {
            _ if !options.exact => String::new(),
            Some(encoding) => format!(", exact: Some(crate::exact::Encoding::{encoding:?})"),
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

    writeln!(
        out,
        "pub static MISTRAL_FRAMINGS: &[(&str, &str, u16)] = &["
    )
    .unwrap();
    for (model, tokenizer) in catalog.models() {
        if let Some(api) = catalog.count_api(model) {
            if api.provider == stopdividingbyfour_registry::CountProvider::Mistral {
                if let Some(first_user) = api.single_message_overhead {
                    writeln!(out, "({model:?}, {:?}, {first_user}),", tokenizer.as_str()).unwrap();
                }
            }
        }
    }
    writeln!(out, "];").unwrap();

    if options.estimate {
        writeln!(
            out,
            "pub static GEMINI_FRAMINGS: &[(&str, crate::GeminiFraming)] = &["
        )
        .unwrap();
        for (model, _) in catalog.models() {
            if let Some(frame) = catalog.count_api(model).and_then(|api| api.gemini_framing) {
                writeln!(out, "({model:?}, crate::{frame:?}),").unwrap();
            }
        }
        writeln!(out, "];").unwrap();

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
        let mut framing = |model: &str| {
            let framing = catalog
                .framing(model)
                .unwrap_or_else(|| panic!("missing framing for request model {model}"));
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
                    framing(model),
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
            prefix != name
                && stopdividingbyfour_registry::prefix_matches(name, prefix)
                && runnable.contains(id.as_str())
        })
    };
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

    // Adapt the public catalog aliases here so the generic catalog stays private to the registry.
    macro_rules! bundled_media {
        ($catalog:ident, $kind:ident) => {{
            let dir = $catalog::bundled_dir();
            println!("cargo::rerun-if-changed={}", dir.display());
            let catalog = $catalog::read(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
            emit_media(
                &mut out,
                stringify!($kind),
                catalog
                    .entries()
                    .map(|entry| (entry.id().as_str(), entry.formula)),
                catalog.models().map(|(name, id)| (name, id.as_str())),
                catalog.prefixes().map(|(name, id)| (name, id.as_str())),
            );
            catalog
        }};
    }
    let image_catalog = bundled_media!(ImageCatalog, Image);
    let audio_catalog = bundled_media!(AudioCatalog, Audio);
    bundled_media!(VideoCatalog, Video);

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

fn emit_media<'a, F: Literal>(
    out: &mut String,
    kind: &str,
    entries: impl Iterator<Item = (&'a str, F)>,
    models: impl Iterator<Item = (&'a str, &'a str)>,
    prefixes: impl Iterator<Item = (&'a str, &'a str)>,
) {
    let name = kind.to_uppercase();
    let specs: Vec<_> = entries
        .map(|(id, formula)| {
            format!(
                "crate::{kind}Spec {{ id: crate::{kind}SpecId::new({id:?}).unwrap(), formula: {} }}",
                formula.literal()
            )
        })
        .collect();
    writeln!(
        out,
        "pub static {name}_SPECS: [crate::{kind}Spec<'static>; {}] = [{}];",
        specs.len(),
        specs.join(", ")
    )
    .unwrap();
    for (suffix, rules) in [
        ("MODELS", models.collect::<Vec<_>>()),
        ("PREFIXES", prefixes.collect()),
    ] {
        writeln!(
            out,
            "pub static {name}_{suffix}: [(&str, &str); {}] = {rules:?};",
            rules.len()
        )
        .unwrap();
    }
}

trait Literal {
    fn literal(self) -> String;
}

macro_rules! scalar_literals {
    ($($scalar:ident),+) => {
        $(impl Literal for $scalar {
            fn literal(self) -> String {
                self.to_string()
            }
        })+
    };
}

scalar_literals!(u32, u64, bool);

macro_rules! nonzero_literals {
    ($($ty:ident),+) => {
        $(impl Literal for $ty {
            fn literal(self) -> String {
                format!("core::num::{}::new({self}).unwrap()", stringify!($ty))
            }
        })+
    };
}

nonzero_literals!(NonZeroU8, NonZeroU32, NonZeroU64);

impl Literal for Option<NonZeroU32> {
    fn literal(self) -> String {
        match self {
            Some(value) => format!("core::num::NonZeroU32::new({value})"),
            None => "None".to_owned(),
        }
    }
}

impl Literal for PatchLimits {
    fn literal(self) -> String {
        format!(
            "crate::PatchLimits {{ max_dim: {}, max_patches: {} }}",
            self.max_dim.literal(),
            self.max_patches.literal()
        )
    }
}

// List each field once, using its name for both the binding and the emitted field.
// Exhaustive patterns catch new variants and fields when the build script compiles.
macro_rules! formula_literals {
    (@value $path:ident) => { $path.to_owned() };
    (@value $path:ident, $($field:ident),+) => {{
        let fields = [$(format!("{}: {}", stringify!($field), $field.literal())),+];
        format!("{} {{ {} }}", $path, fields.join(", "))
    }};
    ($ty:ident { $($variant:ident $({ $($field:ident),+ })?),+ $(,)? }) => {
        impl Literal for $ty {
            fn literal(self) -> String {
                match self {
                    $(Self::$variant $({ $($field),+ })? => {
                        let path = concat!("crate::", stringify!($ty), "::", stringify!($variant));
                        formula_literals!(@value path $(, $($field),+)?)
                    }),+
                }
            }
        }
    };
}

formula_literals!(SmallSide {
    Round,
    Scale,
    Clamp,
});

formula_literals!(ImageFormula {
    OpenAiTile { low_tokens, base_tokens, tile_tokens, max_dim, short_side, tile_size },
    Patch { patch_size, multiplier_num, multiplier_den, low, high, auto },
    AnthropicPatch { patch_size, max_edge, max_patches },
    SmartResize { patch_size, min_patches, max_patches, small_side, row_tokens, boundary_tokens },
    Inkling { patch_size },
    DeepSeekV41 { min_pixels, low_max_dim },
    NemotronGrid { patch_size, min_patches, max_patches },
    Phi4Tile { tile_size, max_tiles, patch_size },
    AspectTile { tile_size, max_tiles, tile_tokens },
    LiquidTile { patch_size, min_patches, max_patches, tile_size, max_tiles },
    GeminiCrop { max_dim, small_threshold, min_crop, max_crop, crop_tokens },
    MoonVit { patch_size, max_edge, max_patches },
    BudgetGrid { patch_size, max_patches },
    GeminiTile { small_threshold, small_tokens, tile_size, tile_tokens },
    CohereTile { auto_threshold, max_dim, short_side, tile_size, tile_tokens },
    BestFitTile { tile_size, max_tiles, tile_tokens, boundary_tokens },
    PixelArea { min_pixels, max_pixels, pixels_per_token },
    Fixed { tokens, low_tokens },
});

formula_literals!(AudioFormula {
    LinearRate { tokens_num, tokens_den_ms, min_tokens, overhead },
    Chunked { chunk_ms, tokens_per_chunk, overhead },
});

formula_literals!(VideoFormula {
    Static { default_tokens, low_tokens, medium_tokens, high_tokens, timestamp_tokens, audio_tokens_per_second },
    Nova { max_frames, resample },
    MiMo,
    Qwen { max_frames, max_seconds, pixel_budget },
    QwenOmni { max_frames, max_seconds, budget, audio_milli_rate },
    OpenAiRead,
    Voyage,
    Jina,
    GeminiEmbedding { cloud },
    Perceptron,
    Seed { audio },
    Marengo,
    Frames { per_frame, overhead },
    Grid { side, temporal, row_separator },
    Gemma,
});

fn format_framing(framing: Framing) -> String {
    // `Debug` prints the struct literals, without their paths.
    format!("{framing:?}")
        .replace("ToolFraming {", "crate::ToolFraming {")
        .replacen("Framing {", "crate::Framing {", 1)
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
