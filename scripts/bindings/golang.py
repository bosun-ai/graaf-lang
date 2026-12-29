"""Go engine methods and records. JSON payloads keep their original bytes."""

import subprocess
from contract import Types, alternatives, camel, fields, nullable, pascal, rename_refs, summary


def exported(name):
    return {"id": "ID", "json_schema": "JSONSchema"}.get(name, pascal(name))


class Go(Types):
    scalars = {"string": "string", "boolean": "bool", "integer": "int", "span": "[2]int"}

    def named(self, name):
        return {"Diagnostic": "Error", "Json": "json.RawMessage"}.get(name, name)

    def by_schema(self, node):
        # The Go API accepts one graph struct. Entry is absent for structural graphs.
        return self.render(next(iter(node["by_schema"].values())))

    def array(self, item, _minimum):
        return "[]" + item

    def optional(self, item):
        return item if item.startswith(("[]", "map[")) else "*" + item

    def mapping(self, item):
        return "map[string]" + item

    def literal(self, value):
        return "string"

    def record_fields(self, name, variants):
        # Coalesce tagged alternatives. A missing pointer/slice means this
        # alternative does not carry the field. Keep explicit JSON null intact.
        keys = {}
        for record in variants:
            for key, node, opt in fields(record):
                kind = self.render(node)
                if key in keys:
                    previous = keys[key]
                    if previous[0] != kind and not {previous[0], kind} <= self.string_names:
                        raise ValueError(f"{name}.{key}: incompatible Go member types")
                    previous[1] += int(not opt)
                else:
                    keys[key] = [kind, int(not opt), summary(record["properties"][key])]
        for key, (kind, required, doc) in keys.items():
            optional = required != len(variants)
            if kind == "Requirements":
                yield 'Requires string `json:"requires,omitempty"`'
                yield 'RequiresAll []string `json:"-"`'
                continue
            if optional and (key == "label" or kind == "int" or
                             kind not in self.scalars.values() and kind not in self.string_names
                             and not kind.startswith(("[]", "map[", "*", "json."))):
                kind = self.optional(kind)
            if doc:
                yield f"// {doc}"
            suffix = ",omitempty" if optional else ""
            yield f'{exported(key)} {kind} `json:"{key}{suffix}"`'

    def definitions(self, api):
        self.string_names = {k for k, node in api.types.items()
                             if "enum" in node or all(v.get("type") == "string" for v in alternatives(node))}
        # Each engine method has a single Go signature. The alternatives
        # share a Go representation and can all be passed directly to it.
        aliases = {record: name for name, family in api.families.items()
                   for record in family.values() if name != record}
        for name, node in api.types.items():
            if name in aliases:
                main = aliases[name]
                yield f"// {name} uses the shared {main} representation. Options selects the schema."
                yield f"type {name} = {main}\n"
                continue
            if name in ("Kind", "Requirements", "Part"):
                continue  # These untagged unions use Go JSON codecs.
            # A field required only by some schemas is optional on the shared record.
            records = api.families[name].values() if name in api.families else [name]
            variants = [variant for item in dict.fromkeys(records)
                        for variant in alternatives(rename_refs(api.types[item], aliases))]
            if doc := summary(node):
                yield f"// {self.named(name)} — {doc}"
            if name in self.string_names:
                yield f"type {name} = string"
                for value in node.get("enum", [v.get("const") for v in variants]):
                    if value:
                        yield f'const {name}{pascal(value)} = "{value}"'
            elif "properties" in variants[0]:
                yield f"type {self.named(name)} struct {{"
                yield from self.record_fields(name, variants)
                yield "}"
            else:
                yield f"type {name} {self.render(node)}"
            yield ""

    def function(self, op):
        name = exported(op.name)
        params = ["ctx context.Context"]
        result = self.render(op.result)
        request = [f'Op: "{op.name}"']
        args = []
        if op.name in ("schema", "json_schema"):
            params.append("name string")
            request.append("Options: Options{Schema: name}")
        elif op.name != "schemas":
            for key, node in op.args:
                variable = camel(key)
                if key == "selection":
                    variable = "options.Selection"
                else:
                    params.append(f"{variable} {self.render(node)}")
                if key in ("source", "graph"):
                    request.append(f"{exported(key)}: &{variable}")
                else:
                    if not nullable(node) and self.render(node).startswith("[]"):
                        variable = f"list({variable})"
                    if key == "after":
                        variable = "normalize(after)"
                    args.append(f'"{key}": {variable}')
            params.append("options Options")
            request.append("Options: options")
        if args:
            request.append("Args: map[string]any{" + ", ".join(args) + "}")
        verb, rest = op.doc.split(" ", 1)
        verb = {"Apply": "applies", "Match": "matches"}.get(verb, verb.lower() + "s")
        yield f"// {name} {verb} {rest}"
        yield f'func (e *Engine) {name}({", ".join(params)}) ({result}, error) {{'
        yield f'  return call[{result}](ctx, e, request{{{", ".join(request)}}})'
        yield "}\n"


def generate(api):
    types = Go()
    lines = ["// Code generated by scripts/bindings/generate.py. DO NOT EDIT.",
             "package graaf", "", 'import (', '"context"', '"encoding/json"', ")", ""]
    lines.extend(types.definitions(api))
    for op in api.operations:
        lines.extend(types.function(op))
    return subprocess.check_output(["gofmt"], input="\n".join(lines), text=True).splitlines()
