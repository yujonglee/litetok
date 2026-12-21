/// Defines an extension module entry point that registers stopdividingbyfour, for a crate whose whole
/// extension is stopdividingbyfour. `module` sets the classes' `__module__`, defaulting to the module's own name.
/// The expansion uses `::pyo3`, so the host crate depends on the same pyo3 directly.
///
/// ```ignore
/// stopdividingbyfour::pyo3::pymodule!(fn _stopdividingbyfour, module = "stopdividingbyfour");
/// ```
#[macro_export]
macro_rules! pymodule {
    ($vis:vis fn $name:ident) => {
        #[::pyo3::pymodule]
        $vis fn $name(m: &::pyo3::Bound<'_, ::pyo3::types::PyModule>) -> ::pyo3::PyResult<()> {
            $crate::register(m)
        }
    };
    ($vis:vis fn $name:ident, module = $module:expr) => {
        #[::pyo3::pymodule]
        $vis fn $name(m: &::pyo3::Bound<'_, ::pyo3::types::PyModule>) -> ::pyo3::PyResult<()> {
            $crate::register_as(m, $module)
        }
    };
}
