//! Python bindings: `litetok._litetok`, re-exported by `litetok/__init__.py`.
//! The classes live in `litetok::pyo3` so other extensions can embed the same API.

litetok::pyo3::pymodule!(fn _litetok, module = "litetok");
