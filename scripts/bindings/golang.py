"""Go engine methods and records. JSON payloads keep their original bytes."""

import subprocess
from contract import Types, alternatives, camel, edit_name, fields, nullable, pascal, rename_refs, summary


def exported(name):
    return {"id": "ID", "json_schema": "JSONSchema"}.get(name, pascal(name))


class Go(Types):
    scalars = {"string": "string", "boolean": "bool", "integer": "int", "span": "[2]int"}

    def named(self, name):
        if name.startswith(("Located", "Revision")) or name in {"Preview", "RequirementParts", "Token"}:
            return name[0].lower() + name[1:]
        return {"Diagnostic": "Error", "Json": "json.RawMessage"}.get(name, name)

    def by_schema(self, node):
        # The Go API accepts one graph struct. Entry is absent for structural graphs.
        return self.render(next(iter(node["by_schema"].values())))

    def array(self, item, _minimum):
        return "[]" + item

    def optional(self, item):
        return item if item == "Scalar" or item.startswith(("[]", "map[")) else "*" + item

    def mapping(self, item):
        return "map[string]" + item

    def literal(self, value):
        return "string"

    def tags(self, name, variants):
        """Keep Serde discriminants as named Go types, including flattened edits."""
        tags = {}
        for record in variants:
            for field, node in record["properties"].items():
                if isinstance(node, dict) and "const" in node:
                    tags.setdefault(field, {})[node["const"]] = None
        for field, values in tags.items():
            tag = name + ("Kind" if pascal(field) == name else pascal(field))
            self.string_names.add(tag)
            yield field, tag, values

    def record_fields(self, name, variants, tags):
        # Coalesce tagged alternatives. A missing pointer/slice means this
        # alternative does not carry the field. Keep explicit JSON null intact.
        keys = {}
        for record in variants:
            for key, node, opt in fields(record):
                kind = tags.get(key, self.render(node))
                if key in keys:
                    previous = keys[key]
                    if previous[0] != kind and not {previous[0], kind} <= self.string_names:
                        raise ValueError(f"{name}.{key}: incompatible Go member types")
                    previous[1] += int(not opt)
                else:
                    keys[key] = [kind, int(not opt), summary(record["properties"][key])]
        for key, (kind, required, doc) in keys.items():
            optional = required != len(variants)
            if name == "SchemaInfo" and key == "fields":
                kind = "FieldSet"
            if optional and kind != "Requirements" and (key == "label" or kind == "int" or
                             kind not in self.scalars.values() and kind not in self.string_names
                             and not kind.startswith(("[]", "map[", "*", "json."))):
                kind = self.optional(kind)
            if doc:
                yield f"// {doc}"
            # A nil Requirements slice means absent. An explicit [] must reach
            # its JSON encoder so the nonempty conjunction rule still applies.
            suffix = ""
            if optional:
                suffix = ",omitzero" if kind in ("Requirements", "Scalar") else ",omitempty"
            yield f'{exported(key)} {kind} `json:"{key}{suffix}"`'

    def definitions(self, api):
        self.string_names = {k for k, node in api.types.items()
                             if "enum" in node or all(v.get("type") == "string" for v in alternatives(node))}
        # Each engine method has a single Go signature. The alternatives
        # share a Go representation and can all be passed directly to it.
        aliases = {record: name for name, family in api.families.items()
                   for record in family.values() if name != record}
        for name, node in api.types.items():
            if name.startswith(("Edit", "StructuralEdit")):
                continue  # The public Edit methods collect these changes.
            if name in aliases:
                main = aliases[name]
                if not name.startswith(("Located", "Revision")):
                    yield f"// {name} uses the shared {main} representation. Options selects the schema."
                    yield f"type {name} = {main}\n"
                continue
            if name in ("NodeKind", "NodeShape", "Requirements", "Segment"):
                continue  # These untagged unions use Go JSON codecs.
            if name == "Scalar":
                # The Go codec stores either a primitive name or a list of strings.
                for variant in alternatives(node):
                    if "const" in variant:
                        value = variant["const"]
                        yield f'var Scalar{pascal(value)} = Scalar{{name: "{value}"}}'
                    elif list(variant.get("properties", {})) != ["enum"]:
                        raise ValueError(f"unhandled scalar: {variant}")
                yield ""
                continue
            # A field required only by some schemas is optional on the shared record.
            records = api.families[name].values() if name in api.families else [name]
            variants = [variant for item in dict.fromkeys(records)
                        for variant in alternatives(rename_refs(api.types[item], aliases))]
            tags = {}
            if "properties" in variants[0]:
                for field, tag, values in self.tags(name, variants):
                    tags[field] = tag
                    yield f"// {tag} identifies the {field} of a {name}."
                    yield f"type {tag} string"
                    for value in values:
                        yield f'const {tag}{pascal(value)} {tag} = "{value}"'
                    yield ""
            if doc := summary(node):
                yield f"// {self.named(name)} — {doc}"
            if name in self.string_names:
                # Go uses one Edge record for both structural links and outcomes.
                base = "= EdgeKind" if name == "Relation" else "string"
                yield f"type {name} {base}"
                for value in node.get("enum", [v.get("const") for v in variants]):
                    if value:
                        yield f'const {name}{pascal(value)} {name} = "{value}"'
            elif "properties" in variants[0]:
                yield f"type {self.named(name)} struct {{"
                if name in ("SchemaInfo", "Declaration", "EdgeVariant"):
                    yield "origin schemaOrigin"
                yield from self.record_fields(name, variants, tags)
                yield "}"
            else:
                yield f"type {name} {self.render(node)}"
            yield ""

    def function(self, op):
        name = camel(op.name)
        receiver, engine = "e *Engine", "e"
        params = ["ctx context.Context"]
        result = self.render(op.result)
        request = [f'Op: "{op.name}"']
        args = []
        scopes = {"graaf_format": "Formatter", "graaf_schema": "Vocabulary",
                  "graaf_schemars": "Schemars"}
        public = {"schemas", "format", "expected", "requirement"}
        checked = op.owner in ("Checked", "GraphSchema") and op.method != "new"
        if op.owner == "Analysis":
            name, receiver = exported(op.method), "v Analysis"
        elif checked:
            name, receiver, engine = exported(op.method), "c *Checked", "c.engine"
            request += ["Options: c.options", "Graph: &c.graph"]
        elif op.rust == "Segment::path":
            name, receiver, engine = "Path", "s Segments", "s.engine"
        elif op.rust == "Requirements::from_str":
            name = "RequirementsFromStr"
        elif op.owner in scopes and op.name != "syntax_at":
            name, receiver, engine = exported(op.method), "s " + scopes[op.owner], "s.engine"
        elif op.name in public:
            name = "NewRequirement" if op.name == "requirement" else exported(op.method)
        if op.name in ("schema", "json_schema"):
            params.append("name SchemaName")
            request.append("Options: Options{Schema: name}")
        elif op.name != "schemas":
            for key, node in op.args:
                if key == "selection" or key == "graph" and (checked or op.owner == "Analysis"):
                    continue
                variable = "sourceID" if key == "source_id" else camel(key)
                params.append(f"{variable} {self.render(node)}")
                if key in ("source", "graph"):
                    request.append(f"{exported(key)}: &{variable}")
                else:
                    if not nullable(node) and self.render(node).startswith("[]"):
                        variable = f"list({variable})"
                    args.append(f'"{key}": {variable}')
            if op.owner == "Schema":
                params.append("document string")
                request.append("Options: Options{Document: document}")
                request.append("schemaFile: true")
            elif not checked and op.owner != "Analysis":
                params.append("options Options")
                request.append("Options: options")
        arguments = "map[string]any{" + ", ".join(args) + "}"
        if args:
            request.append("Args: " + arguments)
        if name[0].isupper():
            yield comment(name, op.doc)
        yield f'func ({receiver}) {name}({", ".join(params)}) ({result}, error) {{'
        if op.owner == "Analysis":
            yield f'  return query[{result}](ctx, v, "{op.name}", {arguments})'
        else:
            yield f'  return call[{result}](ctx, {engine}, request{{{", ".join(request)}}})'
        yield "}\n"

    def edit(self, op):
        params, data = [], []
        for key, node in op.args:
            name = edit_name(key, "go")
            kind = "Occurrence" if key == "index" else self.render(node)
            params.append(f"{name} {kind}")
            value = "occurrence.index" if key == "index" else name
            if kind.startswith("[]"):
                value = f"list({name})"
            data.append(f'"{key}": {value}')
        yield comment(exported(op.method), op.doc)
        yield f'func (e *Edit) {exported(op.method)}({", ".join(params)}) error {{'
        if any(key == "index" for key, _ in op.args):
            yield "  if err := e.check(occurrence); err != nil {return err}"
        yield f'  return e.push(map[string]any{{"op":"{op.name}", {", ".join(data)}}})'
        yield "}\n"


def comment(name, doc):
    verb, rest = doc.split(" ", 1)
    verb = {"Apply": "applies", "Match": "matches"}.get(verb, verb.lower() + "s")
    return f"// {name} {verb} {rest}"


def generate(api):
    types = Go()
    lines = ["// Code generated by scripts/bindings/generate.py. DO NOT EDIT.", "",
             "package graaf", "", 'import (', '"context"', '"encoding/json"', ")", ""]
    lines.extend(types.definitions(api))
    for op in api.operations:
        if op.needs_request:
            lines.extend(types.function(op))
    for op in api.edits:
        lines.extend(types.edit(op))
    return subprocess.check_output(["gofmt"], input="\n".join(lines), text=True).splitlines()
