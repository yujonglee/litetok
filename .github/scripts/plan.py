import json
import os
import re
import subprocess
import tomllib
from pathlib import Path


def version(manifest):
    value = tomllib.loads(manifest)["workspace"]["package"]["version"]
    if not re.fullmatch(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", value):
        raise ValueError(f"Expected stable release version, got {value}")
    return value


current = version(Path("Cargo.toml").read_text())
node = json.loads(Path("bindings/node/package.json").read_text())
if (node["name"], node["version"]) != ("litetok", current):
    raise ValueError("npm and workspace versions must match")

event = os.environ["GITHUB_EVENT_NAME"]
if event != "pull_request" and os.environ["GITHUB_REF"] != "refs/heads/main":
    raise ValueError("Releases require main")
if event == "push":
    before = subprocess.check_output(["git", "show", os.environ["BEFORE"] + ":Cargo.toml"], text=True)
    previous = version(before)
    if tuple(map(int, current.split("."))) <= tuple(map(int, previous.split("."))):
        print("No version increase")
        raise SystemExit
elif event == "workflow_dispatch" and os.environ["CONFIRM"] != current:
    raise ValueError("Confirm the current version for PyPI only")

with open(os.environ["GITHUB_OUTPUT"], "a") as output:
    print(f"version={current}", file=output)
