use pyo3::prelude::*;
use pyo3::types::PyModule;
use pyo3::PyClass;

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

fn add_class<T: PyClass>(m: &Bound<'_, PyModule>, module: &str) -> PyResult<()> {
    m.add_class::<T>()?;
    m.py().get_type::<T>().setattr("__module__", module)
}

/// Adds every class and function compiled in to `m`, with classes reporting `m`'s name as their `__module__`.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let name = m.name()?;
    register_as(m, &name.to_cow()?)
}

/// Adds every class and function compiled in to `m`, with classes reporting `module` as their
/// `__module__`: the package users import them from, when `m` is a private module re-exported
/// by Python code. The class objects are shared per process, so the last registration names them.
pub fn register_as(m: &Bound<'_, PyModule>, module: &str) -> PyResult<()> {
    add_class::<TextTokenizer>(m, module)?;
    add_class::<ImageCounter>(m, module)?;
    add_class::<AudioCounter>(m, module)?;
    add_class::<VideoCounter>(m, module)?;
    add_class::<Model>(m, module)?;
    add_class::<TokenBreakdown>(m, module)?;
    #[cfg(feature = "sniff")]
    {
        add_class::<ImageDimensions>(m, module)?;
        m.add_function(wrap_pyfunction!(image_dimensions, m)?)?;
    }
    #[cfg(feature = "estimate")]
    {
        add_class::<PrefixEstimate>(m, module)?;
        add_class::<TextEstimate>(m, module)?;
        m.add_function(wrap_pyfunction!(estimate_text, m)?)?;
        m.add_function(wrap_pyfunction!(request_models, m)?)?;
    }
    #[cfg(feature = "providers")]
    {
        add_class::<RequestEstimate>(m, module)?;
        add_class::<Estimator>(m, module)?;
        add_class::<Registry>(m, module)?;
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
