"""Python 3.10+ runtime annotations and the package's public functions."""

from contract import GENERATED, Types, alternatives, choices, fields, summary, variant_name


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

    def record_type(self, name, record):
        required, optional = [], []
        for key, node, opt in fields(record):
            target = optional if opt else required
            target.append((key, self.render(node)))
        # Functional TypedDict syntax supports the Graaf key "from".
        base = f"_{name}" if optional else name
        yield f'{base} = TypedDict("{base}", {{'
        for key, ty in required:
            yield f'    "{key}": {ty!r},'
        yield "})"
        if optional:
            yield f"class {name}({base}, total=False):"
            for key, ty in optional:
                yield f"    {key}: {ty}"
        if doc := summary(record):
            yield f"{name}.__doc__ = {doc!r}"
        yield ""

    def definitions(self, api):
        aliases = {}
        for name, node in api.types.items():
            if "properties" in node:
                yield from self.record_type(name, node)
            else:
                types = []
                for item in alternatives(node):
                    if "properties" in item:
                        variant = variant_name(name, item)
                        yield from self.record_type(variant, item)
                        types.append(variant)
                    else:
                        types.append(self.render(item))
                aliases[name] = self.union(types)
        for name, annotation in aliases.items():
            yield f"{name}: TypeAlias = {annotation}"


def function(op, default):
    types = Python()
    output = types.render(op.result)
    name = op.name
    if name == "schemas":
        yield f"def schemas() -> {output}:"
        call = '_call("schemas")'
    elif name in ("schema", "json_schema"):
        yield f'def {name}(name: SchemaName = "{default}") -> {output}:'
        call = f'_call("{name}", schema=name)'
    else:
        def param(key):
            return "prefix" if name == "expected" and key == "source" else key

        required = [f"{param(k)}: {types.render(v)}" for k, v in op.required]
        optional = [f"{k}: {types.render(v)} | None = None" for k, v in op.optional]
        data = [f"{k}={param(k)}" for k, _ in op.args]
        document = 'document: str = "<memory>"'
        if name == "load":
            required = ["path: str | _File"]
            document = ""
            call = "parse(_read(path), schema=schema, document=str(path))"
        else:
            call = f'_call("{name}", schema=schema, document=document, {", ".join(data)})'

        def signature(schema, result):
            args = [*required, "*", *optional, "schema: " + schema]
            if document:
                args.append(document)
            return f'def {name}({", ".join(args)}) -> {result}:'

        if "by_schema" in op.result:
            for names, result in choices(op.result):
                declared = types.render({"enum": names})
                if default in names:
                    declared += f' = "{default}"'
                yield "@overload"
                yield signature(declared, types.render(result)) + " ..."
            yield "@overload"
            yield signature("SchemaName", output) + " ..."
        yield signature(f'SchemaName = "{default}"', output)
    yield f'    """{op.doc}"""'
    if name == "load":
        yield f"    return {call}"
    else:
        yield f"    return cast({output}, {call})"


def generate(api):
    yield f"# {GENERATED}"
    yield "from __future__ import annotations"
    yield "from pathlib import Path as _File"
    yield "from typing import Literal, TypeAlias, TypedDict, cast, overload"
    yield "from ._runtime import _call, _read\n"
    yield 'Json: TypeAlias = "str | bool | int | float | None | list[Json] | dict[str, Json]"\n'
    yield from Python().definitions(api)
    for op in api.operations:
        yield "\n"
        yield from function(op, api.default)
        if op.name == "parse":
            yield "\n"
            yield from function(type(op)("load", "Read a UTF-8 file and keep its path in errors.", op.args, op.result), api.default)
    yield "\nloads = parse\ndumps = format\n"
    exports = ["Json", *api.types, *(op.name for op in api.operations), "load", "loads", "dumps"]
    for name, node in api.types.items():
        if "oneOf" in node or "anyOf" in node:
            exports.extend(variant_name(name, record) for record in alternatives(node) if "properties" in record)
    yield "__all__ = ["
    for name in sorted(exports):
        yield f'    "{name}",'
    yield "]"
