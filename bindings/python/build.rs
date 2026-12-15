// maturin passes these itself. They let `cargo build` produce a loadable module on macOS too,
// which the training pipeline relies on.
fn main() {
    pyo3_build_config::add_extension_module_link_args();
}
