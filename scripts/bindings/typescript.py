"""TypeScript declarations and ESM functions for Node and the browser."""

from contract import GENERATED, Types, alternatives, camel, fields, summary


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

    def record(self, node):
        parts = [f"{key}{'?' if opt else ''}: {self.render(value)}" for key, value, opt in fields(node)]
        return "{ " + "; ".join(parts) + " }"

    def definition(self, name, node):
        if help_text := summary(node):
            yield f"/** {help_text} */"
        if "properties" in node:
            yield f"export interface {name} {{"
            for key, field, optional in fields(node):
                if doc := summary(node["properties"][key]):
                    yield f"    /** {doc} */"
                yield f"    {key}{'?' if optional else ''}: {self.render(field)};"
            yield "}"
        elif len(alternatives(node)) > 1 and any("properties" in n for n in alternatives(node)):
            yield f"export type {name} ="
            for option in alternatives(node):
                if help_text := summary(option):
                    yield f"    /** {help_text} */"
                yield f"    | {self.render(option)}"
            yield ";"
        else:
            yield f"export type {name} = {self.render(node)};"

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
    yield 'import { call } from "./runtime.js";\n'
    yield "export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };\n"
    yield f"export interface Options<S extends SchemaName = {route}> {{"
    yield "    /** Select a registered schema independently of the graph text. */"
    yield "    schema?: S;"
    yield "    /** Name the document in diagnostics. No file is opened. */"
    yield "    document?: string;"
    yield "}\n"
    for name, node in api.types.items():
        yield from types.definition(name, node)
        yield ""
    for name, family in api.families.items():
        cases = "; ".join(f"{key}: {value}" for key, value in family.items())
        yield f"/** The {name} type used with schema S. */"
        yield f"export type {name}For<S extends SchemaName> = {{ {cases} }}[S];\n"
    for op in api.operations:
        yield from function(api, op)
        yield ""
