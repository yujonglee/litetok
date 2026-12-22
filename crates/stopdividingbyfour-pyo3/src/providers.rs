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
pub struct Estimator(providers::Estimator);

#[pymethods]
impl Estimator {
    /// A custom model takes precedence over a built-in one with the same ID.
    #[new]
    #[pyo3(signature = (*, models=None))]
    fn new(models: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let Some(models) = models else {
            return Ok(Self(providers::Estimator::default()));
        };
        // `json` takes no `Sequence` other than a list or tuple.
        let json = match models.cast::<PySequence>() {
            Ok(models) => to_json(models.to_list()?.as_any())?,
            Err(_) => to_json(models)?,
        };
        let result: Result<_> =
            providers::Estimator::from_json(&json, FieldCase::Snake).map_err(Into::into);
        Ok(Self(result?))
    }

    /// Estimated input tokens of an Anthropic Messages body (`POST /v1/messages`).
    fn estimate_messages(&self, body: &Bound<'_, PyAny>) -> PyResult<RequestEstimate> {
        estimate(body, |json| self.0.estimate_messages(json))
    }

    /// Estimated input tokens of an OpenAI Chat Completions body (`POST /v1/chat/completions`).
    fn estimate_chat_completions(&self, body: &Bound<'_, PyAny>) -> PyResult<RequestEstimate> {
        estimate(body, |json| self.0.estimate_chat_completions(json))
    }

    /// Estimated input tokens of an OpenAI Responses body (`POST /v1/responses`).
    fn estimate_responses(&self, body: &Bound<'_, PyAny>) -> PyResult<RequestEstimate> {
        estimate(body, |json| self.0.estimate_responses(json))
    }

    /// Estimated input tokens of one nonempty user message.
    fn estimate_single_user(&self, model: &str, text: &str) -> Result<usize> {
        Ok(self.0.estimate_single_user(model, text)?)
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
