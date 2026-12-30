"""Python 3.10+ runtime annotations and the package's public functions."""

import json
import subprocess
import sys

from contract import GENERATED, Types, alternatives, edit_name, fields, summary, variant_name
from records import schema


class Python(Types):
    scalars = {"string": "str", "boolean": "bool", "integer": "int", "span": "tuple[int, int]"}

    def literal(self, value):
        return f'Literal["{value}"]'

    def array(self, item, _minimum):
        return f"list[{item}]"

    def optional(self, item):
        return f"{item} | None"

    def mapping(self, item):
        return f"dict[str, {item}]"


def models(api):
    """Generate typed records with native names for values with behavior."""
    overrides = {name: f"graaf_lang._values.{name}" for name in ("Json", "Span", "Path")}
    command = [
        sys.executable, "-m", "datamodel_code_generator",
        "--input-file-type", "jsonschema", "--output-model-type", "typing.TypedDict",
        "--target-python-version", "3.10", "--formatters", "builtin",
        "--enum-field-as-literal", "all", "--use-schema-description",
        "--type-overrides", json.dumps(overrides),
        "--custom-file-header", f"# {GENERATED}", "--disable-timestamp",
    ]
    data = json.dumps(schema(api, name_variants=True))
    return subprocess.check_output(command, input=data, text=True).splitlines()


def request(op, default):
    """Emit the typed, internal part of the call next to the protocol types."""
    types = Python()
    output = types.render(op.result)
    name = op.name
    if name == "schemas":
        yield f"def schemas() -> {output}:"
        call = '_call("schemas")'
    elif op.owner == "Schema":
        args = [f"{k}: {types.render(v)}" for k, v in op.required]
        args.extend(["*", *(f"{k}: {types.render(v)} | None = None" for k, v in op.optional),
                     'document: str = "<memory>"'])
        data = ", ".join(f"{k}={k}" for k, _ in op.args)
        yield f'def {name}({", ".join(args)}) -> {output}:'
        call = f'_call("{name}", schema=None, document=document, {data})'
    elif name in ("schema", "json_schema"):
        yield f'def {name}(name: SchemaName = "{default}") -> {output}:'
        call = f'_call("{name}", schema=name)'
    else:
        def param(key):
            return "prefix" if name == "expected" and key == "source" else key

        required = [f"{param(k)}: {types.render(v)}" for k, v in op.required]
        optional = [f"{k}: {types.render(v)} | None = None" for k, v in op.optional]
        data = [f"{k}={param(k)}" for k, _ in op.args]
        args = [*required, "*", *optional, f'schema: SchemaName = "{default}"', 'document: str = "<memory>"']
        yield f'def {name}({", ".join(args)}) -> {output}:'
        call = f'_call("{name}", schema=schema, document=document, {", ".join(data)})'
    yield f'    """{op.doc}"""'
    yield f"    return cast({output}, {call})"


def reader(api, name, args, result, body, doc, *, static=False):
    """The Rust catalog chooses the concrete graph type returned to mypy."""
    indent = "    " if static else ""
    if static:
        yield indent + "@staticmethod"
        yield indent + "@overload"
        yield indent + f"def {name}({args}, *, schema: _project.Schema) -> _project.SchemaDocument: ..."
    for schema in [*api.schemas, None]:
        extra = " = " + repr(api.default) if not schema or schema == api.default else ""
        ty = f'Literal["{schema}"]' if schema else "SchemaName"
        out = result.format(g=schema or " | ".join(api.schemas))
        tail = f"*, schema: {ty}{extra}"
        if name in ("from_str", "from_str_with_spans", "with_syntax"):
            tail += ', document: str = "<memory>"'
        sig = f"def {name}({args}, {tail}) -> {out}:"
        if static:
            yield indent + "@staticmethod"
        yield indent + "@overload"
        yield indent + sig + " ..."
    if static:
        yield indent + "@staticmethod"
        sig = f"def {name}({args}, *, schema: SchemaName | _project.Schema = '{api.default}') -> {out} | _project.SchemaDocument:"
    yield indent + sig
    yield indent + f'    """{doc}"""'
    if static:
        yield indent + "    from .. import _project"
        yield indent + "    if isinstance(schema, _project.Schema):"
        yield indent + "        return _project.SchemaDocument(document, source, schema)"
    for line in body.splitlines():
        yield indent + "    " + line
    yield ""


def methods(api):
    types = Python()
    yield "class Analysis(_View):"
    yield '    """Ask questions about one checked graph and its selected edges."""'
    for op in api.methods("Analysis"):
        args = [(k, types.render(v)) for k, v in op.required if k != "graph"]
        params = ", ".join(["self", *(f"{k}: {ty}" for k, ty in args)])
        data = "".join(f", {k}={k}" for k, _ in args)
        if paths := api.paths(op.result):
            data += f", _paths={paths!r}"
        result = types.render(op.result)
        yield f"\n    def {op.method}({params}) -> {result}:"
        yield f'        """{op.doc}"""'
        yield f'        return cast({result}, self._query("{op.name}"{data}))'

    yield "\n\nclass Edit(_Batch[_G]):"
    yield '    """Collect changes to a single revision. Apply them together."""'
    for op in api.edits:
        params, data = ["self"], []
        for key, node in op.args:
            name = edit_name(key, "python")
            kind = types.render(node)
            if kind in api.families:
                kind = types.union(list(api.families[kind].values()))
            kind = {"index": "Occurrence", "path": "Sequence[Segment | _Segment]"}.get(key, kind)
            params.append(f"{name}: {kind}")
            value = {"index": "self._index(occurrence)", "path": "_Segment._parts(path)"}.get(key, name)
            data.append(f'"{key}": {value}')
        yield f"\n    def {op.method}({', '.join(params)}) -> None:"
        yield f'        """{op.doc}"""'
        yield f'        self._push({{"op": "{op.name}", {", ".join(data)}}})'

    yield "\n\nclass Document(_Revision[_G]):"
    yield '    """Source, graph and locations belonging to one revision."""\n'
    yield from reader(api, "parse", "document: str, source: str", "Document[{g}]",
                      "return Document(document, source, schema)",
                      "Read a checked document and keep its source ranges.", static=True)
    yield from reader(api, "from_str", "source: str", "Checked[{g}]",
                      "return Checked._read(parse(source, schema=schema, document=document), schema, document)",
                      "Read a checked graph. Select the schema independently of the text.")
    yield from reader(api, "from_str_at", "document: str, source: str", "Checked[{g}]",
                      "return from_str(source, schema=schema, document=document)",
                      "Read text and label all errors with the document path.")
    yield from reader(api, "from_file", "path: str | _File", "Checked[{g}]",
                      "return from_str_at(str(path), _read(path), schema=schema)",
                      "Read a UTF-8 file and keep its path in errors.")
    yield from reader(api, "from_str_with_spans", "source: str", "tuple[Checked[{g}], SourceMap]",
                      "doc = Document.parse(document, source, schema=schema)\nreturn doc.checked(), doc.locations()",
                      "Pair a checked graph with the byte ranges of its fields.")
    yield from reader(api, "with_syntax", "source: str", "tuple[Checked[{g}], SourceMap, Syntax]",
                      "doc = Document.parse(document, source, schema=schema)\nreturn doc.checked(), doc.locations(), doc.syntax()",
                      "Keep syntax tokens, field ranges and the graph together.")


def records(api):
    types = Python()
    for name in ("SchemaInfo", "EdgeVariant", "Declaration"):
        yield f"class _{name}Record:"
        yield f"    _data: {name}"
        for key, node, opt in fields(api.types[name]):
            if name == "SchemaInfo" and key in ("fields", "ports"):
                continue
            ty = types.render(node)
            if opt:
                ty += " | None"
            yield "\n    @property"
            yield f"    def {key if key != 'from' else 'from_'}(self) -> {ty}:"
            if doc := summary(api.types[name]["properties"][key]):
                yield f'        """{doc}"""'
            expr = f'self._data.get("{key}")' if opt else f'self._data["{key}"]'
            yield f"        return {expr}"
        yield "\n"


def generate(api):
    yield f"# {GENERATED}"
    yield "from __future__ import annotations"
    yield "from collections.abc import Sequence"
    yield "from pathlib import Path as _File"
    yield "from typing import TYPE_CHECKING, Literal, TypeAlias, cast, overload"
    yield "if TYPE_CHECKING:"
    yield "    from .. import _project"
    yield "from .._runtime import _call, _read"
    yield "from .._graph import Checked, Segment as _Segment, _G, _View"
    yield "from .._document import Occurrence, Syntax, _Batch, _Revision\n"
    yield "from .models import *"
    yield "from .._values import Json as Json, Path as Path, Span as Span\n"
    yield "SourceMap: TypeAlias = dict[str, Span]\n"
    yield from records(api)
    for op in api.operations:
        if op.owner != "Analysis" and op.needs_request:
            yield from request(op, api.default)
            yield "\n"
    yield from methods(api)

    exports = ["Json", "Analysis", "Document", "Edit", "SourceMap", "schemas",
               "from_str", "from_str_at", "from_file", "from_str_with_spans"]
    exports.extend(op.name for op in api.operations if op.direct_export)
    for name, node in api.exported.items():
        exports.append(name)
        if len(alternatives(node)) > 1:
            exports.extend(variant_name(name, record) for record in alternatives(node) if "properties" in record)
    yield "\n__all__ = ["
    for name in sorted(exports):
        yield f'    "{name}",'
    yield "]"
