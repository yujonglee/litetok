"""Writes generated/reference.json for the wheel that `stopdividingbyfour-python:build:wheel` builds."""

import json
import sys
import tempfile
from pathlib import Path
from zipfile import ZipFile

root = Path(__file__).parent
sys.path.insert(0, str(root))

from extract import extract  # noqa: E402

[wheel] = (root / "../../bindings/python/dist").glob("*.whl")
with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as directory:
    ZipFile(wheel).extractall(directory)
    # Before the site packages, which may hold an older development build.
    sys.path.insert(0, directory)
    import stopdividingbyfour

    reference, problems = extract(stopdividingbyfour)
if problems:
    sys.exit("The Python API is not fully documented:\n" + "\n".join(f"- {problem}" for problem in problems))
output = root / "generated" / "reference.json"
output.parent.mkdir(exist_ok=True)
output.write_text(json.dumps(reference, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
