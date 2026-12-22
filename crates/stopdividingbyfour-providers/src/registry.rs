use std::sync::Arc;
use stopdividingbyfour_runtime::{snapshot::BoundSnapshot, Model};

use crate::{Error, Result};

/// Upper bound for a decoded registry response in bytes.
pub const MAX_REGISTRY_BYTES: usize = stopdividingbyfour_runtime::snapshot::MAX_BYTES;

/// A result of an [`HttpClient`].
type HttpResult = std::result::Result<String, Box<dyn std::error::Error + Send + Sync>>;

/// Set to a base URL, it replaces [`REGISTRY_URL`] for requests that give none.
pub const URL_VARIABLE: &str = "STOPDIVIDINGBYFOUR_REGISTRY_URL";
#[doc = include_str!("offline.md")]
pub const OFFLINE_VARIABLE: &str = "STOPDIVIDINGBYFOUR_OFFLINE";

/// Where `apps/registry` serves the model data of this repository's main branch.
pub const REGISTRY_URL: &str = "https://registry.stopdividingbyfour.com/v1";

/// A complete, immutable catalog generation. Use `model` for individual
/// counters or pass a clone to [`crate::EstimatorBuilder::registry`].
#[derive(Clone, Debug)]
pub struct Registry {
    snapshot: Arc<BoundSnapshot>,
    json: Arc<str>,
}

impl Registry {
    /// Decode, validate all references and bind to locally available engines.
    pub fn from_json(json: &str) -> Result<Self> {
        let snapshot = BoundSnapshot::from_json(json).map_err(Error::Registry)?;
        Ok(Self {
            snapshot: Arc::new(snapshot),
            json: json.into(),
        })
    }

    /// Lookup is local and never downloads a tokenizer.
    pub fn model(&self, id: &str) -> Option<Model> {
        self.snapshot.model(id)
    }

    /// Explicit IDs. Prefix rules can resolve additional names.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.snapshot.ids()
    }

    /// Starts a download, to choose where it comes from, which version, and the HTTP client.
    pub fn request() -> RegistryRequest {
        RegistryRequest::default()
    }

    /// Downloads the current registry. Short for `Registry::request().fetch()`.
    #[doc = include_str!("offline.md")]
    #[cfg(feature = "fetch")]
    pub fn fetch() -> Result<Self> {
        Self::request().fetch()
    }

    /// The file it was read from, to save and pass to [`from_json`](Self::from_json) later.
    pub fn json(&self) -> &str {
        &self.json
    }

    /// The version of the data. It goes up with every change.
    pub fn version(&self) -> u32 {
        self.snapshot.version()
    }
}

/// Downloads a registry file. Implemented for closures, and for `ureq::Agent` with the `fetch`
/// feature.
pub trait HttpClient {
    /// The body of a successful response to a GET request. Any other status is an error.
    fn get(&self, url: &str) -> HttpResult;
}

impl<F, E> HttpClient for F
where
    F: Fn(&str) -> std::result::Result<String, E>,
    E: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    fn get(&self, url: &str) -> HttpResult {
        self(url).map_err(Into::into)
    }
}

#[cfg(feature = "fetch")]
impl HttpClient for ureq::Agent {
    fn get(&self, url: &str) -> HttpResult {
        let mut response = ureq::Agent::get(self, url).call()?;
        Ok(response
            .body_mut()
            .with_config()
            .limit(MAX_REGISTRY_BYTES as u64)
            .read_to_string()?)
    }
}

/// Which registry to download, and from where.
///
/// ```
/// use stopdividingbyfour_providers::Registry;
///
/// let request = Registry::request().url("https://models.internal/v1").version(3);
/// assert_eq!(request.target()?, "https://models.internal/v1/3.json");
/// # Ok::<(), stopdividingbyfour_providers::Error>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct RegistryRequest {
    url: Option<String>,
    version: Option<u32>,
}

impl RegistryRequest {
    /// The base URL, in place of [`URL_VARIABLE`] and [`REGISTRY_URL`].
    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// One version, which never changes, in place of the newest.
    #[must_use]
    pub fn version(mut self, version: u32) -> Self {
        self.version = Some(version);
        self
    }

    /// The URL of the file, for a client that cannot implement [`HttpClient`], such as an async
    /// one. Pass the response body to [`read`](Self::read). Fails when [`OFFLINE_VARIABLE`]
    /// blocks downloads.
    pub fn target(&self) -> Result<String> {
        if std::env::var_os(OFFLINE_VARIABLE).is_some_and(|value| !value.is_empty() && value != "0")
        {
            return Err(Error::Offline);
        }
        let variable = || {
            std::env::var(URL_VARIABLE)
                .ok()
                .filter(|url| !url.is_empty())
        };
        let url = self.url.clone().or_else(variable);
        let base = url.as_deref().unwrap_or(REGISTRY_URL).trim_end_matches('/');
        Ok(match self.version {
            Some(version) => format!("{base}/{version}.json"),
            None => format!("{base}/latest.json"),
        })
    }

    /// Reads the file, and fails if it is not the requested version.
    pub fn read(&self, json: &str) -> Result<Registry> {
        let registry = Registry::from_json(json)?;
        match self.version {
            Some(version) if version != registry.version() => Err(Error::Registry(format!(
                "expected version {version}, not {}",
                registry.version()
            ))),
            _ => Ok(registry),
        }
    }

    /// Downloads with `client`, unless [`OFFLINE_VARIABLE`] blocks downloads.
    pub fn fetch_with(&self, client: &impl HttpClient) -> Result<Registry> {
        self.read(&client.get(&self.target()?).map_err(Error::Fetch)?)
    }

    /// Downloads the requested registry version or the latest by default, using `ureq`
    /// with a 3-second timeout.
    #[doc = include_str!("offline.md")]
    #[cfg(feature = "fetch")]
    pub fn fetch(&self) -> Result<Registry> {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(3)))
            .build();
        self.fetch_with(&ureq::Agent::new_with_config(config))
    }
}
