"""Joins extension signatures and Python types with the installed package's docstrings."""

import ast
import inspect
import re
from pathlib import Path

OBJECT_NEW_DOC = object.__new__.__doc__


def attribute_docs(body):
    """Docstrings written below an assignment, which Python does not keep at runtime."""
    docs = {}
    for node, following in zip(body, body[1:]):
        if not (isinstance(following, ast.Expr) and isinstance(following.value, ast.Constant)):
            continue
        if isinstance(node, ast.AnnAssign):
            target = node.target
        elif isinstance(node, ast.Assign):
            target = node.targets[0]
        else:
            continue
        if isinstance(target, ast.Name) and isinstance(following.value.value, str):
            docs[target.id] = inspect.cleandoc(following.value.value)
    return docs


def is_property(node):
    return any(isinstance(item, ast.Name) and item.id == "property" for item in node.decorator_list)


def is_static(node):
    return any(isinstance(item, ast.Name) and item.id == "staticmethod" for item in node.decorator_list)


def dedent(source, column):
    first, *rest = source.split("\n")
    return "\n".join([first, *(line[column:] for line in rest)])


class Extractor:
    def __init__(self, module):
        self.module = module
        root = Path(module.__file__).parent
        self.definitions = {}
        self.sources = {}
        self.problems = []
        self.load(root / f"_{module.__name__}.pyi")
        self.aliases = attribute_docs(self.load(root / "__init__.py"))

    def load(self, path):
        source = path.read_text(encoding="utf-8")
        tree = ast.parse(source, filename=str(path))
        self.sources.update((node, source) for node in ast.walk(tree))
        for node in tree.body:
            if isinstance(node, (ast.ClassDef, ast.FunctionDef)):
                self.definitions[node.name] = node
            elif isinstance(node, ast.Assign) and isinstance(node.targets[0], ast.Name):
                self.definitions[node.targets[0].id] = node
        return tree.body

    def doc(self, value, name):
        doc = inspect.cleandoc(value or "")
        if not doc:
            self.problems.append(f"{name} has no docstring")
        return doc

    def source(self, node):
        return dedent(ast.get_source_segment(self.sources[node], node), node.col_offset)

    def function_signature(self, node, name=None):
        text = re.sub(r":\s*\.\.\.$", "", self.source(node))
        if name:
            # A constructor is called by its class name, without `cls` and the return type.
            text = re.sub(r"^def __(new|init)__\(\s*(cls|self)(,[ ]?)?", f"{name}(", text)
            text = text[: text.rindex(")") + 1]
        return text

    def bases(self, node):
        """The class and its private bases, whose fields readers see as its own."""
        for base in node.bases:
            if isinstance(base, ast.Name) and base.id.startswith("_") and base.id in self.definitions:
                yield from self.bases(self.definitions[base.id])
        yield node

    def member(self, owner, node):
        name = f"{owner}.{node.name}"
        if node.name in ("__new__", "__init__"):
            # PyO3 drops the docs of `#[new]`, so the class docstring describes the constructor.
            doc = getattr(getattr(self.module, owner), node.name).__doc__
            return {
                "name": "constructor",
                "kind": "constructor",
                "signature": self.function_signature(node, owner),
                "doc": None if doc == OBJECT_NEW_DOC else self.doc(doc, name),
            }
        attribute = getattr(getattr(self.module, owner), node.name, None)
        doc = self.doc(attribute.__doc__ if attribute is not None else None, name)
        if is_property(node):
            signature = f"{node.name}: {self.source(node.returns)}"
            return {"name": node.name, "kind": "property", "signature": signature, "doc": doc}
        signature = self.function_signature(node)
        if is_static(node):
            return {"name": node.name, "kind": "static", "signature": f"@staticmethod\n{signature}", "doc": doc}
        return {"name": node.name, "kind": "method", "signature": signature, "doc": doc}

    def class_symbol(self, node):
        members = []
        for owner in self.bases(node):
            fields = attribute_docs(owner.body)
            optional = any(keyword.arg == "total" and not keyword.value.value for keyword in owner.keywords)
            for item in owner.body:
                if isinstance(item, ast.FunctionDef):
                    members.append(self.member(node.name, item))
                elif isinstance(item, ast.AnnAssign):
                    name = item.target.id
                    doc = self.doc(fields.get(name), f"{node.name}.{name}")
                    signature = self.source(item)
                    if optional:
                        signature = f"{name}: NotRequired[{self.source(item.annotation)}]"
                    members.append({"name": name, "kind": "property", "signature": signature, "doc": doc})
        typed_dict = hasattr(getattr(self.module, node.name), "__total__")
        return {
            "name": node.name,
            "group": "types" if typed_dict else "classes",
            "signature": f"class {node.name}(TypedDict)" if typed_dict else f"class {node.name}",
            "doc": self.doc(getattr(self.module, node.name).__doc__, node.name),
            "members": members,
        }

    def symbol(self, name):
        node = self.definitions.get(name)
        if node is None or not hasattr(self.module, name):
            self.problems.append(f"{name} is in __all__ but lacks a definition or runtime export")
            return None
        if isinstance(node, ast.ClassDef):
            return self.class_symbol(node)
        if isinstance(node, ast.FunctionDef):
            group, signature = "functions", self.function_signature(node)
            doc = getattr(self.module, name).__doc__
        else:
            group, signature, doc = "types", self.source(node), self.aliases.get(name)
        return {"name": name, "group": group, "signature": signature, "doc": self.doc(doc, name), "members": []}


def extract(module):
    """The reference of `module`, and what is wrong with it."""
    extractor = Extractor(module)
    symbols = [symbol for name in module.__all__ if (symbol := extractor.symbol(name))]
    return {"language": "python", "package": module.__name__, "symbols": symbols}, extractor.problems
