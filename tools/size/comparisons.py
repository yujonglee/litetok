"""Resolve competitors only when explicitly refreshing the docs snapshot."""

import hashlib
import json
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from install import NPM, PIP, install_python, installed_bytes

LOCKS = Path(__file__).resolve().parent / "locks"


def python_size(directory, name, version, lock, update):
    wheels = directory / "wheels"
    requirement = f"{name}=={version}"
    args = [requirement] if update else ["--require-hashes", "-r", lock]
    subprocess.run([*PIP, "download", "--only-binary=:all:", "--dest", wheels, *args], check=True)
    files = sorted(wheels.glob("*.whl"))
    installed = install_python(directory, wheels, requirement)
    if update:
        lines = []
        for path in files:
            package, release = path.name.split("-")[:2]
            with path.open("rb") as stream:
                digest = hashlib.file_digest(stream, "sha256").hexdigest()
            lines.append(f"{package}=={release} --hash=sha256:{digest}\n")
        lock.write_text("".join(lines))
    return sum(path.stat().st_size for path in files), installed


def npm_size(directory, name, version, lock, update):
    manifest = {"name": "size-consumer", "private": True, "dependencies": {name: version}}
    (directory / "package.json").write_text(json.dumps(manifest))
    if not update:
        shutil.copyfile(lock, directory / "package-lock.json")
    subprocess.run([*NPM, "install" if update else "ci", "--include=optional"], cwd=directory, check=True)
    modules = directory / "node_modules"
    # npm's hidden lock lists the installed tree, excluding other platforms' optional packages.
    packages = json.loads((modules / ".package-lock.json").read_text())["packages"]
    archives = {pkg["resolved"]: pkg["integrity"] for pkg in packages.values()}
    packed = json.loads(subprocess.check_output([
        *NPM, "pack", "--dry-run", "--json", "--prefer-offline", *archives,
    ], cwd=directory))
    if sorted(pkg["integrity"] for pkg in packed) != sorted(archives.values()):
        raise ValueError(f"Downloaded tarballs do not match the installed tree for {name}")
    if update:
        shutil.copyfile(directory / "package-lock.json", lock)
    return sum(pkg["size"] for pkg in packed), installed_bytes(modules)


def compare(comparisons, update):
    with TemporaryDirectory() as staging:
        locks = Path(staging) if update else LOCKS
        for ecosystem, measure, suffix in [("python", python_size, ".txt"), ("npm", npm_size, ".json")]:
            for name, version in comparisons[ecosystem].items():
                print(f"Measuring {ecosystem} {name} {version}", flush=True)
                lock = locks / (name.replace("/", "-") + suffix)
                with TemporaryDirectory() as tmp:
                    download, installed = measure(Path(tmp), name, version, lock, update)
                yield {
                    "ecosystem": ecosystem, "name": name, "version": version,
                    "downloadBytes": download, "installedBytes": installed,
                }
        if update:
            shutil.copytree(locks, LOCKS, dirs_exist_ok=True)
