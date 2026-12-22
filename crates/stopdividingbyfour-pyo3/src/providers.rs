use pyo3::exceptions::{PyException, PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{IntoPyDict, PyDict, PySequence};
use stopdividingbyfour_providers::{self as providers, FieldCase};

use crate::error::Result;

/// Estimated input tokens of a provider request body.
#[pyclass(frozen, eq, hash, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RequestEstimate {
    /// Tokens for text.
    #[pyo3(get)]
    pub text: usize,
    /// Tokens for images.
    #[pyo3(get)]
    pub image: usize,
    /// Tokens for audio.
    #[pyo3(get)]
    pub audio: usize,
    /// Tokens the provider adds around the content.
    #[pyo3(get)]
    pub overhead: usize,
    /// Whether the estimator was trained on provider counts of requests with this shape.
    #[pyo3(get)]
    pub calibrated: bool,
}

#[pymethods]
impl RequestEstimate {
    /// Total input tokens.
    #[getter]
    fn total(&self) -> usize {
        self.text + self.image + self.audio + self.overhead
    }

    fn __repr__(&self) -> String {
        let calibrated = if self.calibrated { "True" } else { "False" };
        format!(
            "RequestEstimate(text={}, image={}, audio={}, overhead={}, total={}, calibrated={calibrated})",
            self.text,
            self.image,
            self.audio,
            self.overhead,
            self.total()
        )
    }
}

fn to_json(value: &Bound<'_, PyAny>) -> PyResult<String> {
    let py = value.py();
    // `json` serializes only `dict`; `default=dict` lets it take any other `Mapping`.
    let options = [("default", py.get_type::<PyDict>())].into_py_dict(py)?;
    py.import("json")?
        .call_method("dumps", (value,), Some(&options))?
        .extract()
}

fn estimate(
    body: &Bound<'_, PyAny>,
    estimate: impl FnOnce(&str) -> providers::Result<stopdividingbyfour_runtime::RequestEstimate>,
) -> PyResult<RequestEstimate> {
    let result: Result<_> = estimate(&to_json(body)?).map_err(Into::into);
    let result = result?;
    Ok(RequestEstimate {
        text: result.tokens.text,
        image: result.tokens.image,
        audio: result.tokens.audio,
        overhead: result.tokens.overhead,
        calibrated: result.calibrated,
    })
}

/// The request estimates, with custom models added to the built-in ones.
///
/// A custom model takes precedence over a built-in one with the same ID.
#[pyclass(frozen)]
pub struct Estimator {
    estimator: providers::Estimator,
    /// Why `fetch` fell back to the built-in data, or `None`.
    #[pyo3(get)]
    registry_error: Option<String>,
}

fn build(
    models: Option<&Bound<'_, PyAny>>,
    registry: Option<providers::Registry>,
) -> PyResult<providers::Estimator> {
    let json = match models {
        None => "[]".to_string(),
        // `json` takes no `Sequence` other than a list or tuple.
        Some(models) => match models.cast::<PySequence>() {
            Ok(models) => to_json(models.to_list()?.as_any())?,
            Err(_) => to_json(models)?,
        },
    };
    let result: Result<_> =
        providers::Estimator::from_json(&json, FieldCase::Snake, registry).map_err(Into::into);
    Ok(result?)
}

/// An `httpx.Client`, a `requests.Session` or the like. `None` is `urllib`, which keeps an HTTP
/// client out of the wheel.
struct HttpClient<'a, 'py> {
    py: Python<'py>,
    client: Option<&'a Bound<'py, PyAny>>,
}

impl HttpClient<'_, '_> {
    fn download(&self, url: &str) -> PyResult<String> {
        let py = self.py;
        let body = if let Some(client) = self.client {
            let response = client.call_method1("get", (url,))?;
            if !response.hasattr("raise_for_status")? {
                return Err(PyTypeError::new_err(
                    "http_client.get(url) must return a response like that of httpx.Client or \
                     requests.Session; for an async client, use Registry.from_json",
                ));
            }
            response.call_method0("raise_for_status")?;
            response.getattr("content")?
        } else {
            let urllib = py.import("urllib.request")?;
            let headers = [("User-Agent", "stopdividingbyfour")].into_py_dict(py)?;
            let request = urllib
                .getattr("Request")?
                .call((url,), Some(&[("headers", headers)].into_py_dict(py)?))?;
            let options = [("timeout", 3.0)].into_py_dict(py)?;
            let response = urllib.call_method("urlopen", (request,), Some(&options))?;
            let body = response.call_method1("read", (providers::MAX_REGISTRY_BYTES + 1,));
            response.call_method0("close")?;
            body?
        };
        if body.len()? > providers::MAX_REGISTRY_BYTES {
            return Err(PyValueError::new_err("registry snapshot too large"));
        }
        body.call_method1("decode", ("utf-8",))?.extract()
    }
}

impl providers::HttpClient for HttpClient<'_, '_> {
    fn get(
        &self,
        url: &str,
    ) -> std::result::Result<String, Box<dyn std::error::Error + Send + Sync>> {
        Ok(self.download(url)?)
    }
}

/// Raises a `RuntimeError` when the download fails, and only then.
fn fetch(
    py: Python<'_>,
    url: Option<&str>,
    version: Option<u32>,
    client: Option<&Bound<'_, PyAny>>,
) -> PyResult<providers::Registry> {
    let mut request = providers::Registry::request();
    if let Some(url) = url {
        request = request.url(url);
    }
    if let Some(version) = version {
        if version == 0 {
            return Err(PyValueError::new_err("version must be a positive integer"));
        }
        request = request.version(version);
    }
    request
        .fetch_with(&HttpClient { py, client })
        .map_err(|error| {
            let message = error.to_string();
            let providers::Error::Fetch(source) = error else {
                return PyRuntimeError::new_err(message);
            };
            match source.downcast::<PyErr>() {
                // An interrupt, or a client of the wrong type.
                Ok(cause)
                    if !cause.is_instance_of::<PyException>(py)
                        || cause.is_instance_of::<PyTypeError>(py) =>
                {
                    *cause
                }
                Ok(cause) => {
                    let error = PyRuntimeError::new_err(message);
                    error.set_cause(py, Some(*cause));
                    error
                }
                Err(_) => PyRuntimeError::new_err(message),
            }
        })
}

/// Model data newer than the data in this release, for an `Estimator`.
#[pyclass(frozen)]
pub struct Registry(providers::Registry);

#[pymethods]
impl Registry {
    /// Reads a registry file, without using the network.
    #[staticmethod]
    fn from_json(json: &str) -> Result<Self> {
        Ok(Self(providers::Registry::from_json(json)?))
    }

    /// Downloads the requested registry version or the latest by default.
    /// A nonempty `STOPDIVIDINGBYFOUR_OFFLINE` value other than `0` blocks downloads.
    #[staticmethod]
    #[pyo3(signature = (*, url=None, version=None, http_client=None))]
    fn fetch(
        py: Python<'_>,
        url: Option<&str>,
        version: Option<u32>,
        http_client: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        fetch(py, url, version, http_client).map(Self)
    }

    /// The version of the data. It goes up with every change.
    #[getter]
    fn version(&self) -> u32 {
        self.0.version()
    }

    /// The file it was read from, to save and pass to `from_json` later.
    #[getter]
    fn json(&self) -> &str {
        self.0.json()
    }

    fn __repr__(&self) -> String {
        format!("Registry(version={})", self.0.version())
    }
}

#[pymethods]
impl Estimator {
    /// A custom model takes precedence over a built-in one with the same ID.
    #[new]
    #[pyo3(signature = (*, models=None, registry=None))]
    fn new(
        models: Option<&Bound<'_, PyAny>>,
        registry: Option<PyRef<'_, Registry>>,
    ) -> PyResult<Self> {
        Ok(Self {
            estimator: build(models, registry.map(|registry| registry.0.clone()))?,
            registry_error: None,
        })
    }

    /// Downloads a registry, then adds the custom models. Without a `version`, a failed download
    /// leaves the built-in data in use and sets `registry_error`. With one, it raises.
    #[staticmethod]
    #[pyo3(signature = (*, models=None, url=None, version=None, http_client=None))]
    fn fetch(
        py: Python<'_>,
        models: Option<&Bound<'_, PyAny>>,
        url: Option<&str>,
        version: Option<u32>,
        http_client: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let (registry, registry_error) = match fetch(py, url, version, http_client) {
            Ok(registry) => (Some(registry), None),
            Err(error) if version.is_none() && error.is_instance_of::<PyRuntimeError>(py) => {
                (None, Some(error.value(py).to_string()))
            }
            Err(error) => return Err(error),
        };
        Ok(Self {
            estimator: build(models, registry)?,
            registry_error,
        })
    }

    /// The version of the registry, or `None` when only the built-in data is in use.
    #[getter]
    fn registry_version(&self) -> Option<u32> {
        self.estimator.registry_version()
    }

    /// Estimated input tokens of an Anthropic Messages body (`POST /v1/messages`).
    fn estimate_messages(&self, body: &Bound<'_, PyAny>) -> PyResult<RequestEstimate> {
        estimate(body, |json| self.estimator.estimate_messages(json))
    }

    /// Estimated input tokens of an OpenAI Chat Completions body (`POST /v1/chat/completions`).
    fn estimate_chat_completions(&self, body: &Bound<'_, PyAny>) -> PyResult<RequestEstimate> {
        estimate(body, |json| self.estimator.estimate_chat_completions(json))
    }

    /// Estimated input tokens of an OpenAI Responses body (`POST /v1/responses`).
    fn estimate_responses(&self, body: &Bound<'_, PyAny>) -> PyResult<RequestEstimate> {
        estimate(body, |json| self.estimator.estimate_responses(json))
    }

    /// Estimate raw text using this generation's model mapping.
    fn count_estimate(&self, model: &str, text: &str) -> Result<usize> {
        Ok(self.estimator.count_estimate(model, text)?)
    }

    /// Estimated input tokens of one nonempty user message.
    fn estimate_single_user(&self, model: &str, text: &str) -> Result<usize> {
        Ok(self.estimator.estimate_single_user(model, text)?)
    }
}

/// Estimated input tokens of an Anthropic Messages body (`POST /v1/messages`).
#[pyfunction]
pub fn estimate_messages(body: &Bound<'_, PyAny>) -> PyResult<RequestEstimate> {
    estimate(body, providers::estimate_messages)
}

/// Estimated input tokens of an OpenAI Chat Completions body (`POST /v1/chat/completions`).
#[pyfunction]
pub fn estimate_chat_completions(body: &Bound<'_, PyAny>) -> PyResult<RequestEstimate> {
    estimate(body, providers::estimate_chat_completions)
}

/// Estimated input tokens of an OpenAI Responses body (`POST /v1/responses`).
#[pyfunction]
pub fn estimate_responses(body: &Bound<'_, PyAny>) -> PyResult<RequestEstimate> {
    estimate(body, providers::estimate_responses)
}
