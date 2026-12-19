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
ref = os.environ.get("GITHUB_REF")
if event == "push":
    if ref != f"refs/tags/v{current}":
        raise ValueError(f"Expected tag v{current}")
    subprocess.run(["git", "merge-base", "--is-ancestor", "HEAD", "origin/main"], check=True)
elif event == "workflow_dispatch":
    if ref != "refs/heads/main" or os.environ["CONFIRM"] != current:
        raise ValueError("Confirm the current version on main for PyPI only")
elif event != "pull_request":
    raise ValueError(f"Unexpected event: {event}")

tools = tomllib.loads(Path("mise.toml").read_text())["tools"]
pins = {name: tools[name] for name in ("node", "npm", "python", "maturin")}
pins["rust"] = tools["rust"]["version"]
for name, pin in pins.items():
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", pin):
        raise ValueError(f"Pin {name} to an exact version in mise.toml")

with open(os.environ["GITHUB_OUTPUT"], "a") as output:
    print(f"version={current}", file=output)
    print(f"tools={json.dumps(pins)}", file=output)
