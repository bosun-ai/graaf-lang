"""Read a project's Graaf schema once and use it to check documents."""

from __future__ import annotations

import json
from copy import deepcopy
from pathlib import Path

from ._runtime import GraafError, _read
from .codegen import api


class Schema:
    """A project schema checked by the Rust reader. The built-in catalog stays unchanged."""

    def __init__(self, document: str, source: str):
        self._definition = api.schema_from_str_at(source, document=document)

    @classmethod
    def load(cls, path: str | Path) -> Schema:
        """Read a local UTF-8 schema. Errors keep its path and byte ranges."""
        return cls.from_str_at(str(path), _read(path))

    @classmethod
    def from_str_at(cls, document: str, source: str) -> Schema:
        """Check a Schema document held in memory."""
        return cls(document, source)

    @classmethod
    def from_str_with_spans(cls, document: str, source: str) -> tuple[Schema, api.SourceMap]:
        """Check a schema and locate its declarations in the same read."""
        read = api.schema_from_str_with_spans(source, document=document)
        schema = cls.__new__(cls)
        schema._definition = read["definition"]
        return schema, read["locations"]

    @classmethod
    def from_json_at(cls, document: str, source: str | api.SchemaDefinition) -> Schema:
        """Check a JSON string or the typed data returned by definition."""
        if not isinstance(source, str):
            try:
                source = json.dumps(source, allow_nan=False, ensure_ascii=False)
            except (ValueError, TypeError, RecursionError) as error:
                raise GraafError(document, "$", str(error)) from error
        schema = cls.__new__(cls)
        schema._definition = api.schema_from_json_at(source, document=document)
        return schema

    @property
    def name(self) -> str:
        """The graph name expected before the opening brace."""
        return self._definition["name"]

    @property
    def definition(self) -> api.SchemaDefinition:
        """Return an independent copy suitable for editing or exchanging as JSON."""
        return deepcopy(self._definition)

    def parse(self, document: str, source: str) -> api.GraphInstance:
        """Return checked data, including outgoing links for each node position."""
        return api.schema_parse(self._definition, source, document=document)

    def parse_with_spans(self, document: str, source: str) -> api.GraphRead:
        """Return checked data and the byte ranges of the original fields."""
        return api.schema_parse_with_spans(self._definition, source, document=document)

    def expected(self, prefix: str) -> api.Expected | None:
        """Ask the Rust reader what can follow this incomplete document."""
        return api.schema_expected(self._definition, prefix)

    def suggest_edges(self, *, source_kind: str | None = None, target_kind: str | None = None) -> list[str]:
        """List compatible arrow names once, in declaration order."""
        return api.schema_suggest_edges(self._definition, source_kind=source_kind, target_kind=target_kind)

    def format(self, document: str, source: str) -> str:
        """Check the graph and format it as Graaf text."""
        return api.schema_format(self._definition, source, document=document)

    def to_string(self) -> str:
        """Write this schema as a Graaf document."""
        return api.schema_to_string(self._definition)

    def __str__(self) -> str:
        return self.to_string()


class SchemaDocument:
    """A read-only source revision checked against a project schema."""

    def __init__(self, document: str, source: str, schema: Schema):
        self._source = source
        self._read = schema.parse_with_spans(document, source)

    def source(self) -> str:
        """Return the original text."""
        return self._source

    def checked(self) -> api.GraphInstance:
        """Return a copy of the checked graph."""
        return deepcopy(self._read["graph"])

    def locations(self) -> api.SourceMap:
        """Return half-open UTF-8 byte ranges by field path."""
        return self._read["locations"].copy()
