use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn generate_header() -> String {
    let dir = crate_dir();
    let config = cbindgen::Config::from_file(dir.join("cbindgen.toml"))
        .expect("failed to load cbindgen.toml");
    let bindings = cbindgen::Builder::new()
        .with_crate(&dir)
        .with_config(config)
        .generate()
        .expect("cbindgen failed to generate stopdividingbyfour.h");

    let mut out = Vec::new();
    bindings.write(&mut out);
    String::from_utf8(out)
        .expect("generated header is not UTF-8")
        .replace("\r\n", "\n")
}

#[test]
fn header_is_in_sync_with_cbindgen() {
    let header_path = crate_dir().join("include/stopdividingbyfour.h");
    let generated = generate_header();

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

#[test]
fn c99_smoke_compiles() {
    if cfg!(not(unix)) {
        return;
    }
    let cc = env::var("CC").unwrap_or_else(|_| "cc".to_string());
    if Command::new(&cc).arg("--version").output().is_err() {
        return;
    }

    let dir = crate_dir();
    let mut cmd = Command::new(&cc);
    cmd.args([
        "-std=c99",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-fsyntax-only",
        "-I",
    ])
    .arg(dir.join("include"));
    if cfg!(feature = "estimate") {
        cmd.arg("-DSTOPDIVIDINGBYFOUR_ESTIMATE");
    }
    if cfg!(feature = "exact") {
        cmd.arg("-DSTOPDIVIDINGBYFOUR_EXACT");
    }
    cmd.arg(dir.join("tests/c_smoke.c"));

    let output = cmd.output().expect("failed to invoke C compiler");
    assert!(
        output.status.success(),
        "C99 header check failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn cpp_header_compiles() {
    if cfg!(not(unix)) {
        return;
    }
    let cxx = env::var("CXX").unwrap_or_else(|_| "c++".to_string());
    if Command::new(&cxx).arg("--version").output().is_err() {
        return;
    }

    let dir = crate_dir();
    let mut cmd = Command::new(&cxx);
    cmd.args([
        "-std=c++17",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-fsyntax-only",
        "-x",
        "c++",
        "-I",
    ])
    .arg(dir.join("include"));
    if cfg!(feature = "estimate") {
        cmd.arg("-DSTOPDIVIDINGBYFOUR_ESTIMATE");
    }
    if cfg!(feature = "exact") {
        cmd.arg("-DSTOPDIVIDINGBYFOUR_EXACT");
    }
    cmd.arg(dir.join("tests/c_smoke.c"));

    let output = cmd.output().expect("failed to invoke C++ compiler");
    assert!(
        output.status.success(),
        "C++17 header check failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
