use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use rstest::{fixture, rstest};

#[fixture]
fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn generate_header(dir: &PathBuf) -> String {
    let config = cbindgen::Config::from_file(dir.join("cbindgen.toml"))
        .expect("failed to load cbindgen.toml");
    let bindings = cbindgen::Builder::new()
        .with_crate(dir)
        .with_config(config)
        .generate()
        .expect("cbindgen failed to generate stopdividingbyfour.h");

    let mut out = Vec::new();
    bindings.write(&mut out);
    String::from_utf8(out)
        .expect("generated header is not UTF-8")
        .replace("\r\n", "\n")
}

#[rstest]
fn header_is_in_sync_with_cbindgen(crate_dir: PathBuf) {
    let header_path = crate_dir.join("include/stopdividingbyfour.h");
    let generated = generate_header(&crate_dir);

    if env::var_os("UPDATE_HEADER").is_some() {
        fs::write(&header_path, &generated).expect("failed to write include/stopdividingbyfour.h");
    }

    let committed = fs::read_to_string(&header_path)
        .expect("failed to read include/stopdividingbyfour.h")
        .replace("\r\n", "\n");

    assert_eq!(
        committed, generated,
        "crates/stopdividingbyfour-ffi/include/stopdividingbyfour.h is out of date; run `UPDATE_HEADER=1 cargo test -p stopdividingbyfour-ffi --test header`"
    );
}

#[rstest]
#[case::c99("CC", "cc", &["-std=c99", "-Wall", "-Wextra", "-Werror", "-fsyntax-only"])]
#[case::cpp17("CXX", "c++", &["-std=c++17", "-Wall", "-Wextra", "-Werror", "-fsyntax-only", "-x", "c++"])]
fn header_compiles(
    crate_dir: PathBuf,
    #[case] env_var: &str,
    #[case] default_compiler: &str,
    #[case] flags: &[&str],
) {
    if cfg!(not(unix)) {
        return;
    }
    let compiler = env::var(env_var).unwrap_or_else(|_| default_compiler.to_string());
    if Command::new(&compiler).arg("--version").output().is_err() {
        return;
    }

    let mut cmd = Command::new(&compiler);
    cmd.args(flags).arg("-I").arg(crate_dir.join("include"));
    if cfg!(feature = "estimate") {
        cmd.arg("-DSTOPDIVIDINGBYFOUR_ESTIMATE");
    }
    if cfg!(feature = "exact") {
        cmd.arg("-DSTOPDIVIDINGBYFOUR_EXACT");
    }
    if cfg!(feature = "sniff") {
        cmd.arg("-DSTOPDIVIDINGBYFOUR_SNIFF");
    }
    cmd.arg(crate_dir.join("tests/c_smoke.c"));

    let output = cmd.output().expect("failed to invoke compiler");
    assert!(
        output.status.success(),
        "{compiler} header check failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
