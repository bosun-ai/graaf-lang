"""Ruby module methods and RBS signatures from the same argument lists."""

from contract import GENERATED, Types, alternatives, choices, fields, snake, summary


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


def generate(api):
    yield "# frozen_string_literal: true"
    yield f"# {GENERATED}\n"
    yield "module Graaf"
    for op in api.operations:
        yield f"  # {op.doc}"
        if op.name == "schemas":
            yield "  def self.schemas"
            yield '    request("schemas")'
        elif op.name in ("schema", "json_schema"):
            yield f'  def self.{op.name}(name = "{api.default}")'
            yield f'    request("{op.name}", schema: name)'
        else:
            params = [name for name, _ in op.required]
            params += [f"{name}: nil" for name, _ in op.optional]
            params += [f'schema: "{api.default}"', 'document: "<memory>"']
            data = [f"{k}: {k}" for k, _ in op.args]
            yield f"  def self.{op.name}({', '.join(params)})"
            yield f'    request("{op.name}", schema: schema, document: document, {", ".join(data)})'
        yield "  end\n"
    yield "end"


def methods(api, op):
    types = Ruby()
    output = types.render(op.result)
    if op.name == "schemas":
        yield f"() -> {output}"
    elif op.name in ("schema", "json_schema"):
        yield f"(?schema_name name) -> {output}"
    else:
        def signature(schema, result):
            args = [f"{types.render(v)} {k}" for k, v in op.required]
            args += [f"?{k}: ({types.render(v)})?" for k, v in op.optional]
            args += [schema, "?document: String"]
            if " | " in result:
                result = f"({result})"
            return f"({', '.join(args)}) -> {result}"

        if "by_schema" in op.result:
            for names, item in choices(op.result):
                selector = "?schema" if api.default in names else "schema"
                yield signature(f"{selector}: {types.render({'enum': names})}", types.render(item))
        yield signature("?schema: schema_name", output)


def signatures(api):
    types = Ruby()
    yield f"# {GENERATED}\n"
    yield "module Graaf"
    yield "  type json = nil | bool | Integer | Float | String | Array[json] | Hash[String, json]\n"
    for name, node in api.types.items():
        if doc := summary(node):
            yield f"  # {doc}"
        variants = alternatives(node)
        rendered = [types.render(item) for item in variants]
        yield f"  type {snake(name)} = " + "\n    | ".join(rendered) + "\n"
    for op in api.operations:
        yield f"  # {op.doc}"
        yield f"  def self.{op.name}: " + "\n    | ".join(methods(api, op)) + "\n"
    yield "end"
