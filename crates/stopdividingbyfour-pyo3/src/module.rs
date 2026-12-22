use pyo3::prelude::*;
use pyo3::types::PyModule;

#[cfg(feature = "sniff")]
use crate::functions::image_dimensions;
use crate::functions::{audio_specs, image_specs, tokenizers, video_specs};
#[cfg(feature = "estimate")]
use crate::functions::{estimate_text, request_models, TextEstimate};
#[cfg(feature = "sniff")]
use crate::media::ImageDimensions;
use crate::media::{AudioCounter, ImageCounter, Model, TokenBreakdown, VideoCounter};
#[cfg(feature = "estimate")]
use crate::prefix::PrefixEstimate;
#[cfg(feature = "providers")]
use crate::providers::{
    estimate_chat_completions, estimate_messages, estimate_responses, Estimator, Registry,
    RequestEstimate,
};
use crate::tokenizer::TextTokenizer;

/// Adds every class and function compiled in to `m`, with classes reporting `m`'s name as their `__module__`.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let name = m.name()?;
    register_as(m, &name.to_cow()?)
}

/// Adds every class and function compiled in to `m`, with classes reporting `module` as their
/// `__module__`: the package users import them from, when `m` is a private module re-exported
/// by Python code. The class objects are shared per process, so the last registration names them.
pub fn register_as(m: &Bound<'_, PyModule>, module: &str) -> PyResult<()> {
    m.add_class::<TextTokenizer>()?;
    m.getattr("TextTokenizer")?.setattr("__module__", module)?;
    m.add_class::<ImageCounter>()?;
    m.getattr("ImageCounter")?.setattr("__module__", module)?;
    m.add_class::<AudioCounter>()?;
    m.add_class::<VideoCounter>()?;
    m.getattr("AudioCounter")?.setattr("__module__", module)?;
    m.getattr("VideoCounter")?.setattr("__module__", module)?;
    m.add_class::<Model>()?;
    m.getattr("Model")?.setattr("__module__", module)?;
    m.add_class::<TokenBreakdown>()?;
    m.getattr("TokenBreakdown")?.setattr("__module__", module)?;
    #[cfg(feature = "sniff")]
    {
        m.add_class::<ImageDimensions>()?;
        m.getattr("ImageDimensions")?
            .setattr("__module__", module)?;
        m.add_function(wrap_pyfunction!(image_dimensions, m)?)?;
    }
    #[cfg(feature = "estimate")]
    {
        m.add_class::<PrefixEstimate>()?;
        m.getattr("PrefixEstimate")?.setattr("__module__", module)?;
        m.add_class::<TextEstimate>()?;
        m.getattr("TextEstimate")?.setattr("__module__", module)?;
        m.add_function(wrap_pyfunction!(estimate_text, m)?)?;
        m.add_function(wrap_pyfunction!(request_models, m)?)?;
    }
    #[cfg(feature = "providers")]
    {
        m.add_class::<RequestEstimate>()?;
        m.getattr("RequestEstimate")?
            .setattr("__module__", module)?;
        m.add_class::<Estimator>()?;
        m.getattr("Estimator")?.setattr("__module__", module)?;
        m.add_class::<Registry>()?;
        m.getattr("Registry")?.setattr("__module__", module)?;
        m.add_function(wrap_pyfunction!(estimate_messages, m)?)?;
        m.add_function(wrap_pyfunction!(estimate_chat_completions, m)?)?;
        m.add_function(wrap_pyfunction!(estimate_responses, m)?)?;
    }
    m.add_function(wrap_pyfunction!(tokenizers, m)?)?;
    m.add_function(wrap_pyfunction!(image_specs, m)?)?;
    m.add_function(wrap_pyfunction!(audio_specs, m)?)?;
    m.add_function(wrap_pyfunction!(video_specs, m)?)?;
    Ok(())
}

/// A new module named `name` holding everything [`register`] adds, for `add_submodule`.
/// To make `import name` work too, the host also puts it in `sys.modules` under that name.
pub fn submodule<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyModule>> {
    let m = PyModule::new(py, name)?;
    register(&m)?;
    Ok(m)
}
