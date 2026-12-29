"""Parse and format checked Graaf graphs. Spans use UTF-8 byte offsets."""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any, Literal, TypeAlias, TypedDict, cast, overload

from ._native import request as _request

__all__ = [
    "Conflict", "Entity", "Link", "Multigraph", "Data", "Declaration", "Edge", "EdgeVariant", "GraafError", "Graph", "Hint", "Json", "Node", "Rules", "Schema", "Span", "Variant",
    "dumps", "expected", "load", "loads", "schema", "schemas",
]

Span: TypeAlias = tuple[int, int]
Json: TypeAlias = "str | bool | int | float | None | list[Json] | dict[str, Json]"


class Data(TypedDict):
    Data: Json


class _Metadata(TypedDict, total=False):
    label: str
    meta: dict[str, Json]


class _Node(_Metadata, total=False):
    requires: str | list[str]


class Node(_Node):
    id: str
    kind: Literal["Node"] | Data


_Endpoints = TypedDict("_Endpoints", {"from": str, "to": str})


class Edge(_Endpoints, _Metadata, total=False):
    on: Literal["pass", "fail", "fallback"]


class _Graph(TypedDict, total=False):
    meta: dict[str, Json]


class Graph(_Graph):
    entry: str
    nodes: list[Node]
    edges: list[Edge]


class Entity(_Metadata):
    id: str
    kind: Literal["Node"] | Data


class Link(_Endpoints, _Metadata, total=False):
    on: Literal["link"]


class Multigraph(_Graph):
    nodes: list[Entity]
    edges: list[Link]


class Conflict(TypedDict):
    path: str
    span: Span | None


class Rules(TypedDict):
    reachable: bool
    acyclic: bool
    unique_edges: bool
    edge_rule: str | None


class _Variant(TypedDict, total=False):
    route_only: bool
    description: str
    aliases: list[str]


class Variant(_Variant):
    name: str
    field: str
    unit: bool
    payload: Literal["unit", "record", "newtype"]


_Constraints = TypedDict("_Constraints", {"from": list[str], "to": list[str]})


class EdgeVariant(Variant, _Constraints):
    role: Literal["outcome", "route", "relation"]


class Declaration(TypedDict):
    type: str
    required: str
    default: str


class _Schema(_Endpoints, total=False):
    requires: str


class Schema(_Schema):
    name: str
    rules: Rules
    entry: str | None
    nodes: str
    edges: str
    id: str
    action: str
    kinds: list[Variant]
    ports: list[EdgeVariant]
    kind_required: bool
    port: str
    default_port: str
    header: list[str]
    footer: list[str]
    fields: dict[str, Declaration]


class _HintData(TypedDict, total=False):
    path: str
    excluded: list[str]
    field: str
    nodes: list[str]
    names: list[str]


class Hint(_HintData):
    kind: Literal["nodeKind", "edgeKind", "outcome", "port", "fieldType", "requirement", "key", "value"]


class GraafError(ValueError):
    """The failing document, field, optional span and counterexample route."""

    def __init__(
        self,
        document: str,
        path: str,
        message: str,
        span: Span | None = None,
        route: tuple[Span, ...] = (),
        conflict: Conflict | None = None,
    ):
        super().__init__(f"{document}: {path}: {message}")
        self.document = document
        self.path = path
        self.span = (span[0], span[1]) if span is not None else None
        self.route = tuple((start, end) for start, end in route)
        self.conflict = conflict
        if conflict is not None and conflict["span"] is not None:
            start, end = conflict["span"]
            conflict["span"] = (start, end)


def _call(op: str, schema: str, document: str = "<memory>", **arguments: object) -> Any:
    try:
        body = json.dumps(
            dict(op=op, schema=schema, document=document, **arguments),
            allow_nan=False, ensure_ascii=False, separators=(",", ":"),
        )
        result = json.loads(_request(body))
    except (ValueError, TypeError, RecursionError) as error:
        raise GraafError(document, "$", str(error)) from error
    if "error" in result:
        raise GraafError(**result["error"])
    return result["ok"]


@overload
def loads(source: str, *, schema: Literal["Multigraph"], document: str = "<memory>") -> Multigraph: ...


@overload
def loads(source: str, *, schema: Literal["Graph","Dag"] = "Graph", document: str = "<memory>") -> Graph: ...


@overload
def loads(source: str, *, schema: str, document: str = "<memory>") -> Graph | Multigraph: ...


def loads(source: str, *, schema: str = "Graph", document: str = "<memory>") -> Graph | Multigraph:
    """Parse source under the schema selected by the caller."""
    return cast(Graph | Multigraph, _call("parse", schema, document, source=source))


@overload
def load(path: str | Path, *, schema: Literal["Multigraph"]) -> Multigraph: ...


@overload
def load(path: str | Path, *, schema: Literal["Graph","Dag"] = "Graph") -> Graph: ...


@overload
def load(path: str | Path, *, schema: str) -> Graph | Multigraph: ...


def load(path: str | Path, *, schema: str = "Graph") -> Graph | Multigraph:
    """Read UTF-8 bytes directly so offsets also work with CRLF files."""
    try:
        source = Path(path).read_bytes().decode("utf-8")
    except UnicodeDecodeError as error:
        raise GraafError(str(path), "$", "invalid UTF-8", (error.start, error.end)) from error
    except (OSError, ValueError) as error:
        raise GraafError(str(path), "$", str(error)) from error
    return loads(source, schema=schema, document=str(path))


def dumps(graph: Graph | Multigraph, *, schema: str = "Graph", document: str = "<memory>") -> str:
    """Check graph data, including any edits, before writing Graaf text."""
    return cast(str, _call("format", schema, document, graph=graph))


def schemas() -> list[str]:
    """List the graph types compiled into this package."""
    return cast(list[str], _call("schemas", "Graph"))


def schema(name: str = "Graph") -> Schema:
    """Return the host's vocabulary and structural rules."""
    return cast(Schema, _call("schema", name))


def expected(prefix: str, *, schema: str = "Graph") -> Hint | None:
    """Return the identifier category at the cursor, if any."""
    return cast(Hint | None, _call("expected", schema, source=prefix))
