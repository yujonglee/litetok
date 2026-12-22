"""Writes generated/reference.json for the installed stopdividingbyfour package."""

import json
import sys
from pathlib import Path

import stopdividingbyfour

root = Path(__file__).parent
sys.path.insert(0, str(root))

from extract import extract  # noqa: E402

reference, problems = extract(stopdividingbyfour)
if problems:
    sys.exit("The Python API is not fully documented:\n" + "\n".join(f"- {problem}" for problem in problems))
output = root / "generated" / "reference.json"
output.parent.mkdir(exist_ok=True)
output.write_text(json.dumps(reference, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
