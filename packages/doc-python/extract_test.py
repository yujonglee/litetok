import importlib
import sys
import tempfile
import unittest
from pathlib import Path

from extract import extract

STUB = '''
__all__ = ["Counter", "count"]
class Counter:
    def __new__(
        cls,
        name: str,
    ) -> Counter: ...
    @property
    def name(self) -> str: ...
    @staticmethod
    def make() -> Counter: ...
def count(
    text: str,
    limit: int = 3,
) -> int: ...
'''

RUNTIME = '''
from typing import Literal, TypedDict
from .extension import Counter, count
__all__ = ["Counter", "Options", "Shape", "count"]
Shape = Literal["a", "b"]
"""A shape."""
class _Base(TypedDict):
    id: str
    """The ID."""
class Options(_Base, total=False):
    """Some options."""
    size: int
    """The size."""
'''

EXTENSION = '''
class Counter:
    """Counts."""
    @property
    def name(self):
        """Its name."""
    @staticmethod
    def make():
        """Makes one."""
def count(text, limit=3):
    """Counts text."""
'''


class ExtractTest(unittest.TestCase):
    def extract(self, stub=STUB, runtime=RUNTIME, extension=EXTENSION):
        with tempfile.TemporaryDirectory() as directory:
            name = f"fixture_{self.id().rsplit('.', 1)[-1]}"
            package = Path(directory) / name
            package.mkdir()
            (package / f"_{name}.pyi").write_text(stub)
            (package / "extension.py").write_text(extension)
            (package / "__init__.py").write_text(runtime)
            sys.path.insert(0, directory)
            try:
                return extract(importlib.import_module(name))
            finally:
                sys.path.remove(directory)

    def test_joins_the_stub_with_runtime_docs(self):
        reference, problems = self.extract()
        self.assertEqual(problems, [])
        counter, options, shape, count = reference["symbols"]
        self.assertEqual(
            [(member["kind"], member["signature"], member["doc"]) for member in counter["members"]],
            [
                ("constructor", "Counter(\n    name: str,\n)", None),
                ("property", "name: str", "Its name."),
                ("static", "@staticmethod\ndef make() -> Counter", "Makes one."),
            ],
        )
        self.assertEqual(
            [(member["signature"], member["doc"]) for member in options["members"]],
            [("id: str", "The ID."), ("size: NotRequired[int]", "The size.")],
        )
        self.assertEqual((shape["group"], shape["doc"]), ("types", "A shape."))
        self.assertEqual(shape["signature"], 'Shape = Literal["a", "b"]')
        self.assertEqual(count["signature"], "def count(\n    text: str,\n    limit: int = 3,\n) -> int")

    def test_reports_missing_docs(self):
        _, problems = self.extract(
            extension=EXTENSION.replace('"""Its name."""', "pass"),
            runtime=RUNTIME.replace('    """The size."""\n', ""),
        )
        self.assertEqual(problems, ["Counter.name has no docstring", "Options.size has no docstring"])

    def test_reports_exports_missing_from_the_stub(self):
        _, problems = self.extract(stub=STUB.split("def count(")[0])
        self.assertEqual(problems, ["count is in __all__ but lacks a definition or runtime export"])


if __name__ == "__main__":
    unittest.main()
