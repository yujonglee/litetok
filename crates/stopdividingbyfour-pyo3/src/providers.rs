use pyo3::exceptions::{PyException, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{IntoPyDict, PyDict, PySequence};
use stopdividingbyfour_providers::{self as providers, FieldCase};

use crate::error::Result;

/// Estimated input tokens of a provider request body.
#[pyclass(frozen, eq, hash, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RequestEstimate {
    #[pyo3(get)]
    pub text: usize,
    #[pyo3(get)]
    pub image: usize,
    #[pyo3(get)]
    pub audio: usize,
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

/// `urllib` keeps an HTTP client out of the wheel.
fn download(py: Python<'_>, url: &str, timeout: f64) -> PyResult<String> {
    let urllib = py.import("urllib.request")?;
    let headers = [("User-Agent", "stopdividingbyfour")].into_py_dict(py)?;
    let request = urllib
        .getattr("Request")?
        .call((url,), Some(&[("headers", headers)].into_py_dict(py)?))?;
    let response = urllib.call_method(
        "urlopen",
        (request,),
        Some(&[("timeout", timeout)].into_py_dict(py)?),
    )?;
    let body = response.call_method0("read");
    response.call_method0("close")?;
    body?.call_method1("decode", ("utf-8",))?.extract()
}

#[pymethods]
impl Estimator {
    /// A custom model takes precedence over a built-in one with the same ID.
    #[new]
    #[pyo3(signature = (*, models=None))]
    fn new(models: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        Ok(Self {
            estimator: build(models, None)?,
            registry_error: None,
        })
    }

    /// Downloads current model data, then adds the custom models. Without a `version`, a failed
    /// download leaves the built-in data in use and sets `registry_error`. With one, it raises.
    #[staticmethod]
    #[pyo3(
        signature = (*, models=None, version=None, url=providers::REGISTRY_URL, timeout=3.0),
        text_signature = "(*, models=None, version=None, url='https://registry.stopdividingbyfour.com/v1', timeout=3.0)"
    )]
    fn fetch(
        py: Python<'_>,
        models: Option<&Bound<'_, PyAny>>,
        version: Option<u32>,
        url: &str,
        timeout: f64,
    ) -> PyResult<Self> {
        if version == Some(0) {
            return Err(PyValueError::new_err("version must be a positive integer"));
        }
        let name = version.map_or("latest".to_string(), |version| version.to_string());
        let registry = match download(py, &format!("{url}/{name}.json"), timeout) {
            Ok(json) => providers::Registry::from_json(&json).map_err(|error| error.to_string()),
            // Not an interrupt.
            Err(error) if error.is_instance_of::<PyException>(py) => Err(error.to_string()),
            Err(error) => return Err(error),
        };
        if let Some(version) = version {
            let reason = match &registry {
                Ok(registry) if registry.version() == version => None,
                Ok(_) => Some("the file has another version"),
                Err(error) => Some(error.as_str()),
            };
            if let Some(reason) = reason {
                return Err(PyRuntimeError::new_err(format!(
                    "cannot use registry version {version}: {reason}"
                )));
            }
        }
        let (registry, registry_error) = match registry {
            Ok(registry) => (Some(registry), None),
            Err(error) => (None, Some(error)),
        };
        Ok(Self {
            estimator: build(models, registry)?,
            registry_error,
        })
    }

    /// The version of the fetched data, or `None` when only the built-in data is in use.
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
