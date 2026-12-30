"""Ruby module methods and RBS signatures from the same argument lists."""

from contract import GENERATED, Types, alternatives, edit_name, fields, snake, summary


class Ruby(Types):
    scalars = {"string": "String", "boolean": "bool", "integer": "Integer",
               "span": "[Integer, Integer]"}

    def named(self, name):
        return snake(name)

    def array(self, item, _minimum):
        return f"Array[{item}]"

    def optional(self, item):
        return f"({item})?"

    def mapping(self, item):
        return f"Hash[String, {item}]"

    def record(self, node):
        members = [f'{"?" if opt else ""}"{key}" => {self.render(value)}'
                   for key, value, opt in fields(node)]
        return "{ " + ", ".join(members) + " }"


def params(api, op, *, editing=False):
    """Emit the same receiver and arguments for implementations and signatures."""
    types = Ruby()
    for key, node in op.required:
        if key == "graph" and op.owner in ("Analysis", "Checked", "GraphSchema"):
            continue
        name, kind = key, types.render(node)
        if editing:
            name = edit_name(key, "ruby")
            if key == "index":
                kind = "Occurrence"
            elif key == "path":
                kind = "Array[segment | Segment]"
            elif isinstance(node, dict) and "$ref" in node:
                type_name = node["$ref"].split("/")[-1]
                if type_name in api.families:
                    kind = types.union([snake(v) for v in api.families[type_name].values()])
        if " | " in kind:
            kind = f"({kind})"
        value = "index(occurrence)" if editing and key == "index" else name
        yield name, f"{kind} {name}", f"{key}: {value}"


def method(indent, name, args, doc, result, body, signatures):
    yield f"{indent}# {doc}"
    if signatures:
        sig = ", ".join(ty for _, ty, _ in args)
        yield f"{indent}def {name}: ({sig}) -> {result}\n"
    else:
        params = ", ".join(key for key, _, _ in args)
        yield f"{indent}def {name}" + (f"({params})" if params else "")
        yield f"{indent}  {body}"
        yield f"{indent}end\n"


def owners(api, signatures):
    types = Ruby()
    for scope, owner in (("", "graaf"), ("module Format", "graaf_format"),
                         ("class Schema", "graaf_schema"), ("module Schemars", "graaf_schemars"),
                         ("class Analysis", "Analysis"), ("class Edit", "Edit"),
                         ("class Checked", "Checked")):
        if scope:
            yield f"  {scope}"
        indent = "    " if scope else "  "
        methods = api.edits if owner == "Edit" else api.methods(owner)
        if owner == "graaf":
            methods += api.methods("Registry")
        if owner == "Checked":
            methods += api.methods("GraphSchema")
        for op in methods:
            if op.name in {"schema", "parse", "parse_with_spans", "syntax_at", "check", "reachability_from"}:
                continue
            if not signatures and not op.needs_request:
                continue
            args = list(params(api, op, editing=owner == "Edit"))
            extra = "".join(f", {value}" for _, _, value in args)
            name = op.method
            result = "void" if owner == "Edit" else types.render(op.result)
            if owner == "Edit":
                body = f'push(op: "{name}"{extra})'
            elif owner == "Analysis" and (paths := api.paths(op.result)):
                body = f'query("{op.name}"{extra}, paths: {paths!r})'
            elif owner in ("Analysis", "Checked"):
                body = f'query("{op.name}"{extra})'
            else:
                name = "self." + name
                if op.name == "json_schema":
                    args = [(f'name = "{api.default}"', "?schema_name name", "schema: name")]
                    extra = ", schema: name"
                elif op.name != "schemas":
                    args.extend([(f'schema: "{api.default}"', "?schema: schema_name", ""),
                                 ('document: "<memory>"', "?document: String", "")])
                    extra += ", schema: schema, document: document"
                body = f'Host.request("{op.name}"{extra})'
            yield from method(indent, name, args, op.doc, result, body, signatures)
        if scope:
            yield "  end\n"

    yield "  class Schema"
    for op in api.methods("Schema"):
        constructor = op.method.startswith("from_")
        name = "self." + op.method if constructor else {"to_string": "to_s"}.get(op.method, op.method)
        args, data = [], []
        if op.method not in ("expected", "suggest_edges", "to_string"):
            args.append(("document", "String document", ""))
            data.append("document: document")
        for key, ty, param in params(api, op):
            if key == "definition":
                data.append("definition: @definition")
            elif op.method == "from_json_at":
                args.append((key, "(String | schema_definition) source", ""))
                data.append("source: json_source(source, document)")
            else:
                args.append((key, ty, param))
                data.append(param)
        for key, ty in op.optional:
            args.append((f"{key}: nil", f"?{key}: {types.optional(types.render(ty))}", ""))
            data.append(f"{key}: {key}")
        body = f'Host.request("{op.name}", schema: nil, {", ".join(data)})'
        result = types.render(op.result)
        if op.method == "from_str_with_spans":
            body += '.then { |read| [new(read.fetch("definition")), read.fetch("locations")] }'
            result = "[Schema, source_map]"
        elif constructor:
            body = f"new({body})"
            result = "Schema"
        yield from method("    ", name, args, op.doc, result, body, signatures)
    yield "  end"
    for record in ("SchemaInfo", "EdgeVariant", "Declaration"):
        yield f"  class {record}"
        for key, node, opt in fields(api.types[record]):
            if record == "SchemaInfo" and key in ("fields", "ports"):
                continue
            if doc := summary(api.types[record]["properties"][key]):
                yield f"    # {doc}"
            if signatures:
                ty = types.render(node)
                yield f"    def {key}: () -> {types.optional(ty) if opt else ty}"
            else:
                yield f'    def {key} = @data["{key}"]'
        yield "  end\n"


def generate(api):
    yield "# frozen_string_literal: true"
    yield f"# {GENERATED}\n"
    yield "module Graaf"
    path = api.types["Path"]
    yield f"  # {summary(path)}"
    yield "  Path = Data.define(" + ", ".join(f":{k}" for k, _, _ in fields(path)) + ") do"
    yield "    # Locate each arrow in the original document, in traversal order."
    yield "    def edge_spans(doc) = doc.edge_spans(edges)"
    yield "  end\n"
    yield from owners(api, False)
    yield "end"


def signatures(api):
    types = Ruby()
    yield f"# {GENERATED}\n"
    yield "module Graaf"
    yield "  type json = nil | bool | Integer | Float | String | Array[json] | Hash[String, json]\n"
    for name, node in api.types.items():
        if name == "Path":
            yield "  type path = Path"
            yield "  class Path < Data"
            for key, field, _ in fields(node):
                yield f"    attr_reader {key}: {types.render(field)}"
            yield "    def edge_spans: (Document doc) -> Array[span]"
            yield "  end"
            continue
        if name.startswith(("Located", "Revision", "Edit", "StructuralEdit")) or name in (
                "RequirementParts", "DeclaredMap", "Token", "Preview", "Reachability"):
            continue
        if doc := summary(node):
            yield f"  # {doc}"
        variants = alternatives(node)
        rendered = [types.render(item) for item in variants]
        yield f"  type {snake(name)} = " + "\n    | ".join(rendered) + "\n"
    yield from owners(api, True)
    yield "end"
