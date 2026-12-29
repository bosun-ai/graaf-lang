"""TypeScript declarations and ESM functions for Node and the browser."""

import json
from pathlib import Path
import subprocess

from contract import GENERATED, Types, camel
from records import schema


class TypeScript(Types):
    scalars = {"string": "string", "boolean": "boolean", "integer": "number",
               "span": "readonly [number, number]"}

    def __init__(self, selection="SchemaName"):
        self.selection = selection

    def by_schema(self, node):
        if self.selection in node["by_schema"]:
            return self.render(node["by_schema"][self.selection])
        name = f"{node['family']}For<{self.selection}>"
        return f"{name}[]" if node["array"] else name

    def array(self, item, minimum):
        if minimum == 1:
            return f"[{item}, ...{item}[]]"
        return f"({item})[]" if " | " in item else f"{item}[]"

    def optional(self, item):
        return f"{item} | null"

    def mapping(self, item):
        return f"Record<string, {item}>"

    def signature(self, op, schema, generic):
        params = []
        for key, node in op.required:
            ty = self.render(node)
            if generic and "by_schema" in node:
                ty = f"NoInfer<{ty}>"
            params.append(f"{camel(key)}: {ty}")
        extra = ""
        if op.optional:
            members = "; ".join(f"{camel(k)}?: {self.render(v)}" for k, v in op.optional)
            extra = " & { " + members + " }"
        if generic:
            params.append("options: Options<S> & { schema: S }" + extra)
        elif schema:
            params.append(f"options?: Options{extra}")
        else:
            params.append(f"options: Options<SchemaName>{extra} = {{}}")
        type_params = "<S extends SchemaName>" if generic else ""
        return f"export function {camel(op.name)}{type_params}({', '.join(params)}): {self.render(op.result)}"


def function(api, op):
    types = TypeScript()
    yield f"/** {op.doc} */"
    if op.name == "schemas":
        yield 'export function schemas(): SchemaName[] {'
        yield '    return call("schemas", {});'
    elif op.name in ("schema", "json_schema"):
        yield f'export function {camel(op.name)}(name: SchemaName = "{api.default}"): {types.render(op.result)} {{'
        yield f'    return call("{op.name}", {{schema: name}});'
    else:
        if "by_schema" in op.result or any("by_schema" in v for _, v in op.args):
            yield TypeScript("S").signature(op, True, True) + ";"
            yield f"/** {op.doc} */"
            yield TypeScript(api.default).signature(op, True, False) + ";"
        yield types.signature(op, False, False) + " {"
        data = [key for key, _ in op.args if key in ("source", "graph")]
        args = [f"{key}: {camel(key)}" for key, _ in op.required if key not in data]
        args += [f"{key}: options.{camel(key)}" for key, _ in op.optional]
        if args:
            data.append("args: { " + ", ".join(args) + " }")
        yield f'    return call("{op.name}", options, {{ {", ".join(data)} }});'
    yield "}"


def generate(api):
    types = TypeScript()
    defaults = [name for name in api.schemas if api.types[name] == api.types[api.default]]
    route = types.render({"enum": defaults})
    yield f"// {GENERATED}"
    yield 'import { call } from "./runtime.js";'
    yield 'import { query, segments, View, type Segments, type Requirement as Fact } from "./graph.js";'
    yield 'import { Batch, enqueue, position, type Occurrence } from "./document.js";\n'
    yield f"export interface Options<S extends SchemaName = {route}> {{"
    yield "    /** Select a registered schema independently of the graph text. */"
    yield "    schema?: S;"
    yield "    /** Name the document in diagnostics. No file is opened. */"
    yield "    document?: string;"
    yield "}\n"
    generator = Path(__file__).resolve().parents[2] / "bindings/typescript/declarations.mjs"
    data = json.dumps(schema(api))
    yield subprocess.check_output(["node", generator], input=data, text=True).rstrip() + "\n"
    for name, family in api.families.items():
        if name == "EditOperation":
            continue
        cases = "; ".join(f"{key}: {value}" for key, value in family.items())
        yield f"/** The {name} type used with schema S. */"
        yield f"export type {name}For<S extends SchemaName> = {{ {cases} }}[S];\n"
    for op in api.operations:
        if op.owner != "Analysis" and op.name != "edit":
            yield from function(api, op)
            yield ""
    yield "/** Read a scalar requirement for use in a requires field. */"
    yield "export const Requirements = { fromStr: requirements };\n"
    yield from methods(api)


def methods(api):
    types = TypeScript()
    yield "/** Ask questions about a checked graph or a selection of its arrows. */"
    yield "export class Analysis<S extends SchemaName = SchemaName> extends View<S> {"
    for op in api.methods("Analysis"):
        params = [(k, types.render(v)) for k, v in op.required if k != "graph"]
        args = ", ".join(f"{camel(k)}: {v}" for k, v in params)
        data = ", ".join(f"{k}: {camel(k)}" if k != camel(k) else k for k, _ in params)
        body = ", { " + data + " }" if data else ""
        if paths := api.paths(op.result):
            body = (body or ", {}") + f", {paths!r}"
        yield f"    /** {op.doc} */"
        yield f"    {camel(op.method)}({args}): {types.render(op.result)} {{"
        yield f'        return this[query]("{op.name}"{body});'
        yield "    }"
    yield "}\n"

    yield "/** Collect changes to one source revision. Call apply to check them together. */"
    yield "export class Edit<S extends SchemaName = SchemaName> extends Batch<S> {"
    for op in api.edits:
        params, data = [], []
        for key, node in op.args:
            name = {"from": "old", "to": "replacement", "index": "occurrence"}.get(key, key)
            kind = types.render(node)
            if kind in api.families:
                kind += "For<S>"
            kind = {"index": "Occurrence", "path": "Segments"}.get(key, kind)
            params.append(f"{name}: {kind}")
            value = {"index": "this[position](occurrence)", "path": "segments(path)"}.get(key, name)
            data.append(f"{key}: {value}" if value != key else key)
        yield f"    /** {op.doc} */"
        yield f"    {camel(op.method)}({', '.join(params)}): void {{"
        yield f'        this[enqueue]({{op: "{op.name}", {", ".join(data)}}});'
        yield "    }"
    yield "}"


def exports(api):
    """Only re-export actual Graaf concepts. Raw calls belong to the transport."""
    yield f"// {GENERATED}"
    yield 'export { Analysis, Edit, Requirements, schemas, expected, format as toString } from "./api.js";'
    yield "export type {"
    private = {"Requirements", "Path", "Diagnostic", "DeclaredMap", "Schema", "EdgeVariant", "Declaration", "Segment",
               "Preview", "Requirement", "RequirementParts", "Reachability", "Token",
               "Comparison", "Change", "Rename", "Policy", "Status"}
    names = [name for name in api.types if name not in private and not name.startswith(("Located", "Edit", "StructuralEdit"))]
    for name in sorted([*names, "Json", "Options", *(f"{name}For" for name in api.families if name in names)]):
        yield f"    {name},"
    yield '} from "./api.js";'
    yield 'export { fromFile, toWriter, type Writer, type SourceFile } from "./io.js";'
    yield 'export { GraafError } from "./runtime.js";'
    yield 'export { Checked, Path, Reachability, Requirement, Segment, fromStr, fromStrAt } from "./graph.js";'
    yield 'export { Document, Occurrence, Preview, fromStrWithSpans, type SourceMap } from "./document.js";'
    yield 'export { schemaFor, type Declaration, EdgeVariant, FieldSet, type Schema } from "./schema.js";'
    for name in ("diff", "format", "schema", "schemars"):
        yield f'export * as {name} from "./{name}.js";'
