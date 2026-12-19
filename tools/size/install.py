import subprocess
import sys

PIP = [sys.executable, "-m", "pip", "--disable-pip-version-check", "--quiet"]
NPM = ["npm", "--ignore-scripts", "--no-audit", "--no-fund", "--no-update-notifier", "--loglevel=error"]


def installed_bytes(directory):
    # Count each path once, including metadata, excluding npm's generated install index.
    return sum(
        path.stat().st_size
        for path in directory.rglob("*")
        if not path.is_symlink() and path.is_file() and path != directory / ".package-lock.json"
    )


def install_python(directory, wheels, requirement):
    target = directory / "site-packages"
    subprocess.run([
        *PIP, "install", "--no-compile", "--only-binary=:all:", "--no-index",
        "--find-links", wheels, "--target", target, requirement,
    ], check=True)
    return installed_bytes(target)
