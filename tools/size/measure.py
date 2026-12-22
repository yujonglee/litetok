"""Measure the Check workflow's release archives on the configured consumer platform."""

import argparse
import gzip
import json
import os
import platform
import subprocess
import sys
import tarfile
import tomllib
from datetime import UTC, datetime
from importlib.metadata import version as installed_version
from pathlib import Path
from tempfile import TemporaryDirectory

from install import NPM, install_python, installed_bytes

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def measure_profile(name, files, package_name, version):
    with TemporaryDirectory() as tmp:
        directory = Path(tmp)
        if "wheel" in files:
            if len(files) != 1:
                raise ValueError("Python profiles require exactly one wheel")
            installed = install_python(directory, files["wheel"].parent, f"{package_name}=={version}")
            ecosystem = "python"
        elif "npm_main" in files:
            (directory / "package.json").write_text('{"private":true}')
            optional = "--include=optional" if "npm_native" in files else "--omit=optional"
            subprocess.run([*NPM, "install", "--offline", optional, *files.values()], cwd=directory, check=True)
            modules = directory / "node_modules"
            expected = {"node_modules/" + path.name.removesuffix(f"-{version}.tgz") for path in files.values()}
            actual = json.loads((modules / ".package-lock.json").read_text())["packages"]
            if set(actual) != expected or any(pkg["version"] != version for pkg in actual.values()):
                raise ValueError(f"Unexpected installed packages for {name}: {list(actual)}")
            installed = installed_bytes(modules)
            ecosystem = "npm"
        else:
            raise ValueError(f"Profile {name} requires wheel or npm_main")
    return {
        "name": package_name, "version": version, "profile": name, "ecosystem": ecosystem,
        "downloadBytes": sum(path.stat().st_size for path in files.values()),
        "installedBytes": installed,
    }


def measure_release(directory, config):
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    package_name = json.loads((ROOT / "bindings/node/package.json").read_text())["name"]
    python_name = tomllib.loads((ROOT / "bindings/python/pyproject.toml").read_text())["project"]["name"]
    if python_name != package_name:
        raise ValueError("PyPI and npm package names must match")
    target = config["target"]
    native_name = f"{package_name}-{target}"
    wheels = list((directory / f"wheel-{target}").glob("*.whl"))
    if len(wheels) != 1 or not wheels[0].name.startswith(f"{package_name}-{version}-"):
        raise ValueError(f"Expected one {package_name} {version} wheel for {target}, found {wheels}")
    npm = directory / "npm-tarballs"
    archives = {
        "wheel": wheels[0],
        "npm_main": npm / f"{package_name}-{version}.tgz",
        "npm_native": npm / f"{native_name}-{version}.tgz",
    }
    sizes = {key: path.stat().st_size for key, path in archives.items()}
    with tarfile.open(archives["npm_main"]) as package:
        wasm = package.extractfile(f"package/{package_name}.wasm").read()
        manifest = json.load(package.extractfile("package/package.json"))
        if manifest["optionalDependencies"][native_name] != version:
            raise ValueError("Native dependency does not match the release")
    with tarfile.open(archives["npm_native"]) as package:
        native = package.extractfile(f"package/{package_name}.{target}.node").read()
    for name, binary in [("wasm", wasm), ("native", native)]:
        sizes[f"{name}_raw"] = len(binary)
        sizes[f"{name}_gzip"] = len(gzip.compress(binary, compresslevel=9, mtime=0))
    packages = [
        measure_profile(name, {key: archives[key] for key in keys}, package_name, version)
        for name, keys in config["profiles"].items()
    ]
    return {
        "schemaVersion": 2,
        "measuredAt": datetime.now(UTC).isoformat(),
        "target": target,
        "python": platform.python_version(),
        "pip": installed_version("pip"),
        "npm": subprocess.check_output(["npm", "--version"], text=True).strip(),
        "artifacts": {key: path.name for key, path in archives.items()},
        "artifactBytes": sizes,
        "budgetsBytes": config["budgets_bytes"],
        "packages": packages,
    }


def summarize(report):
    sizes, budgets = report["artifactBytes"], report["budgetsBytes"]
    lines = [
        f"### Package sizes · {report['target']}", "",
        "| Profile | Download (B) | Installed (B) |", "| --- | ---: | ---: |",
        *[f"| {p['profile']} | {p['downloadBytes']:,} | {p['installedBytes']:,} |" for p in report["packages"]],
        "", "| Artifact | Size (B) | Budget (B) |", "| --- | ---: | ---: |",
        *[f"| {name} | {size:,} | {budgets.get(name, '—')} |" for name, size in sizes.items()],
    ]
    summary = "\n".join(lines)
    print(summary)
    if os.getenv("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as stream:
            print(summary, file=stream)
    failures = [f"{key}: {sizes[key]} > {limit} bytes" for key, limit in budgets.items() if sizes[key] > limit]
    if failures:
        raise SystemExit("Size budget exceeded: " + ", ".join(failures))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--artifacts", type=Path, default=ROOT / "target/size")
    source.add_argument("--run-id", type=int, help="Download the artifacts from a Check run for the docs")
    parser.add_argument("--docs", action="store_true", help="Measure comparisons and refresh apps/docs/data/size.json")
    args = parser.parse_args()
    if args.run_id and not args.docs:
        parser.error("--run-id requires --docs")
    config = tomllib.loads((HERE / "size.toml").read_text())
    arch = {"x86_64": "x64", "aarch64": "arm64"}.get(platform.machine())
    if (config["target"] != f"{sys.platform}-{arch}-gnu" or platform.libc_ver()[0] != "glibc"
            or config["python"] != f"{sys.version_info.major}.{sys.version_info.minor}"):
        parser.error(f"Run on {config['target']} with Python {config['python']}")
    if args.run_id:
        with TemporaryDirectory() as tmp:
            subprocess.run([
                "gh", "run", "download", str(args.run_id), "-n", "npm-tarballs",
                "-n", f"wheel-{config['target']}", "-D", tmp,
            ], check=True, cwd=ROOT)
            report = measure_release(Path(tmp), config)
            report["runId"] = args.run_id
    else:
        report = measure_release(args.artifacts.resolve(), config)
        (args.artifacts / "size.json").write_text(json.dumps(report, indent=2) + "\n")
    summarize(report)
    if args.docs:
        from comparisons import compare
        report["packages"].extend(compare(config["comparisons"]))
        (ROOT / "apps/docs/data/size.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
