//! Python bindings: `stopdividingbyfour._stopdividingbyfour`, re-exported by `stopdividingbyfour/__init__.py`.
//! The classes live in `stopdividingbyfour::pyo3` so other extensions can embed the same API.

stopdividingbyfour::pyo3::pymodule!(fn _stopdividingbyfour, module = "stopdividingbyfour");
