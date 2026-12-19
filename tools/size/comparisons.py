"""Resolve competitors only when explicitly refreshing the docs snapshot."""

import json
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from install import NPM, PIP, install_python, installed_bytes


def python_size(directory, name, version):
    wheels = directory / "wheels"
    requirement = f"{name}=={version}"
    subprocess.run([*PIP, "download", "--only-binary=:all:", "--dest", wheels, requirement], check=True)
    download = sum(path.stat().st_size for path in wheels.glob("*.whl"))
    installed = install_python(directory, wheels, requirement)
    return download, installed


def npm_size(directory, name, version):
    manifest = {"name": "size-consumer", "private": True, "dependencies": {name: version}}
    (directory / "package.json").write_text(json.dumps(manifest))
    subprocess.run([*NPM, "install", "--include=optional"], cwd=directory, check=True)
    modules = directory / "node_modules"
    # npm's hidden lock lists the installed tree, excluding other platforms' optional packages.
    packages = json.loads((modules / ".package-lock.json").read_text())["packages"]
    archives = {pkg["resolved"]: pkg["integrity"] for pkg in packages.values()}
    packed = json.loads(subprocess.check_output([
        *NPM, "pack", "--dry-run", "--json", "--prefer-offline", *archives,
    ], cwd=directory))
    if sorted(pkg["integrity"] for pkg in packed) != sorted(archives.values()):
        raise ValueError(f"Downloaded tarballs do not match the installed tree for {name}")
    return sum(pkg["size"] for pkg in packed), installed_bytes(modules)


def compare(comparisons):
    for ecosystem, measure in [("python", python_size), ("npm", npm_size)]:
        for name, version in comparisons[ecosystem].items():
            print(f"Measuring {ecosystem} {name} {version}", flush=True)
            with TemporaryDirectory() as tmp:
                download, installed = measure(Path(tmp), name, version)
            yield {
                "ecosystem": ecosystem, "name": name, "version": version,
                "downloadBytes": download, "installedBytes": installed,
            }
