use pyo3::prelude::*;
use pyo3::types::{IntoPyDict, PyDict};
use stopdividingbyfour_providers as providers;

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

type Estimate = fn(&str) -> providers::Result<stopdividingbyfour_runtime::RequestEstimate>;

fn estimate(body: &Bound<'_, PyAny>, estimate: Estimate) -> PyResult<RequestEstimate> {
    let py = body.py();
    // `json` serializes only `dict`; `default=dict` lets it take any other `Mapping`.
    let options = [("default", py.get_type::<PyDict>())].into_py_dict(py)?;
    let json = py
        .import("json")?
        .call_method("dumps", (body,), Some(&options))?
        .extract::<String>()?;
    let result: Result<_> = estimate(&json).map_err(Into::into);
    let result = result?;
    Ok(RequestEstimate {
        text: result.tokens.text,
        image: result.tokens.image,
        audio: result.tokens.audio,
        overhead: result.tokens.overhead,
        calibrated: result.calibrated,
    })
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
