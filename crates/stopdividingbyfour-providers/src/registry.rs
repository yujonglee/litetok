use serde_json::Value;
use stopdividingbyfour_runtime::CustomModel;

use crate::definition::{parse_model, FieldCase};
use crate::{Error, Result};

/// Where `apps/registry` serves the model data of this repository's main branch.
pub const REGISTRY_URL: &str = "https://registry.stopdividingbyfour.com/v1";

/// Model data newer than the data compiled in, for an [`Estimator`](crate::Estimator).
///
/// ```
/// use stopdividingbyfour_providers::{Estimator, Registry};
///
/// # let json = r#"{"version": 1, "models": []}"#;
/// let registry = Registry::from_json(json)?;
/// let estimator = Estimator::builder().registry(registry).build()?;
/// assert_eq!(estimator.registry_version(), Some(1));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug)]
pub struct Registry {
    pub(crate) version: u32,
    pub(crate) models: Vec<CustomModel>,
}

impl Registry {
    /// Reads a file served under [`REGISTRY_URL`]. Models this release cannot estimate are left
    /// out, such as one whose base it does not have.
    pub fn from_json(json: &str) -> Result<Self> {
        let file: Value =
            serde_json::from_str(json).map_err(|error| Error::Registry(error.to_string()))?;
        let version = file["version"].as_u64().and_then(|v| u32::try_from(v).ok());
        let (Some(version @ 1..), Some(given)) = (version, file["models"].as_array()) else {
            let reason = "expected a version and a list of models";
            return Err(Error::Registry(reason.to_string()));
        };
        let mut models: Vec<CustomModel> = Vec::new();
        for model in given {
            let Ok(model) = parse_model(model, "model", FieldCase::Snake, &[]) else {
                continue;
            };
            // The built-in model is the same, and may be calibrated.
            let base = model.base();
            let unchanged = base.id.as_str() == model.id() && *base.framing == model.framing;
            if !unchanged && models.iter().all(|other| other.id() != model.id()) {
                models.push(model);
            }
        }
        Ok(Self { version, models })
    }

    /// Downloads the current registry. Waits at most 3 seconds.
    #[cfg(feature = "fetch")]
    pub fn fetch() -> Result<Self> {
        Self::download("latest")
    }

    /// Downloads one version of the registry, which never changes. Waits at most 3 seconds.
    #[cfg(feature = "fetch")]
    pub fn fetch_version(version: u32) -> Result<Self> {
        let registry = Self::download(&version.to_string())?;
        if registry.version != version {
            let reason = format!("expected version {version}, not {}", registry.version);
            return Err(Error::Registry(reason));
        }
        Ok(registry)
    }

    #[cfg(feature = "fetch")]
    fn download(name: &str) -> Result<Self> {
        let json = ureq::get(format!("{REGISTRY_URL}/{name}.json"))
            .config()
            .timeout_global(Some(std::time::Duration::from_secs(3)))
            .build()
            .call()
            .and_then(|mut response| response.body_mut().read_to_string())
            .map_err(Box::new)?;
        Self::from_json(&json)
    }

    /// The version of the data. It goes up with every change.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// The models it adds, or uses in place of built-in ones.
    pub fn models(&self) -> &[CustomModel] {
        &self.models
    }
}
