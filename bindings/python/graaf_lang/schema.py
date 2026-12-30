"""Inspect the schema chosen by the host, including permitted arrow endpoints."""

from __future__ import annotations

from dataclasses import dataclass

from .codegen import api
from .codegen.api import is_identifier as is_identifier


class Declaration(api._DeclarationRecord):
    """The three keys a compact declaration reserves."""

    def __init__(self, schema: api.SchemaName, field: str, data: api.Declaration):
        self._schema, self._field, self._data = schema, field, data

    def is_reserved(self, key: str) -> bool:
        """Check whether metadata would overwrite a declared member."""
        return api.is_reserved(self._field, key, schema=self._schema)


@dataclass(frozen=True)
class DeclaredMap:
    """Input and output field names with a compact declaration."""

    input: str
    output: str
    declaration: Declaration


class FieldSet(dict[str, Declaration]):
    """Declared fields and their accepted aliases."""

    def __init__(self, schema: api.SchemaName, fields: dict[str, api.Declaration]):
        self._schema = schema
        super().__init__((k, Declaration(schema, k, v)) for k, v in fields.items())

    def resolve(self, field: str) -> DeclaredMap | None:
        """Resolve a field or alias to its declared names."""
        value = api.resolve_field(field, schema=self._schema)
        if value is None:
            return None
        return DeclaredMap(value["input"], value["output"],
                           Declaration(self._schema, field, value["declaration"]))


@dataclass(frozen=True)
class EdgeVariant(api._EdgeVariantRecord):
    """One typed arrow and its endpoint constraints."""

    _schema: api.SchemaName
    _data: api.EdgeVariant

    def accepts_source(self, source_kind: str) -> bool:
        """Can this arrow leave a node of the given kind?"""
        return api.accepts_source(self.name, source_kind, schema=self._schema)

    def accepts_target(self, target_kind: str) -> bool:
        """Can this arrow enter a node of the given kind?"""
        return api.accepts_target(self.name, target_kind, schema=self._schema)

    def supports_dot(self) -> bool:
        """Can the arrow use the source.kind spelling?"""
        return api.supports_dot(self.name, schema=self._schema)

    def check(self, source_kind: str, target_kind: str) -> None:
        """Raise a diagnostic when the two endpoint kinds cannot be connected."""
        api.check_endpoints(self.name, source_kind, target_kind, schema=self._schema)


class SchemaInfo(api._SchemaInfoRecord):
    """Field names, vocabulary and graph rules registered by the host."""

    def __init__(self, name: api.SchemaName):
        self._data = api.schema(name)
        self.fields = FieldSet(name, self._data["fields"])
        self.ports = [EdgeVariant(name, port) for port in self._data["ports"]]

    def suggest_edges(self, source_kind: str | None = None, target_kind: str | None = None) -> list[EdgeVariant]:
        """List permitted arrows for the endpoint kinds known so far."""
        ports = api.suggest_edges(source_kind=source_kind, target_kind=target_kind, schema=self.name)
        return [EdgeVariant(self.name, port) for port in ports]


def schema_for(name: api.SchemaName = "Graph") -> SchemaInfo:
    """Look up a Graaf schema. Use schemars.schema_for for JSON Schema."""
    return SchemaInfo(name)
