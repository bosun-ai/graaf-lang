"""Give the package generators named schemas for Graaf's JSON values and byte spans."""

from contract import alternatives, fields, is_span, nullable, present, ref, summary, variant_name


def record(node):
    if node is True or not node.keys() - {"description"}:
        return ref("Json")
    doc = {"description": text} if (text := summary(node)) else {}
    if nullable(node):
        return {"anyOf": [record(present(node)), {"type": "null"}], **doc}
    if is_span(node):
        return ref("Span") | doc
    if "$ref" in node:
        return {"$ref": node["$ref"], **doc}

    # Keep optional properties distinct from a required field whose value can be null.
    # Schemars' Rust integer widths are not standard JSON Schema formats.
    out = {k: v for k, v in node.items() if k not in ("format", "description", "additionalProperties")}
    if "properties" in node:
        out["properties"] = {key: record(value) for key, value, _ in fields(node)}
    for key in ("oneOf", "anyOf"):
        if key in node:
            out[key] = [record(option) for option in node[key]]
    if node.get("additionalProperties"):
        out["additionalProperties"] = record(node["additionalProperties"])
    if "items" in node:
        out["items"] = record(node["items"])
    return out | doc


def schema(api, *, name_variants=False):
    """Use SchemaInfo as the root. The other operations refer to definitions by name."""
    definitions = {"Json": {}, "Span": {
        "type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2,
        "description": summary(api.types["Span"]),
    }}
    for name, value in api.types.items():
        if name in definitions or name in api.families["EditOperation"].values():
            continue
        options = alternatives(value)
        if name_variants and len(options) > 1 and any("properties" in opt for opt in options):
            # Python names each record in a union. Give it the Serde tag
            # (ClaimCheckpoint) so a new variant cannot renumber existing ones.
            variants = []
            for option in options:
                if "properties" in option:
                    variant = variant_name(name, option)
                    definitions[variant] = record(option)
                    variants.append(ref(variant))
                else:
                    variants.append(record(option))
            definitions[name] = {"oneOf": variants, "description": summary(value)}
        else:
            definitions[name] = record(value)
    return {"title": "SchemaInfo", **definitions.pop("SchemaInfo"), "$defs": definitions}
