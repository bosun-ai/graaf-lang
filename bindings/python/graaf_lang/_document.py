"""Edits use arrow positions from exactly one source revision."""

from __future__ import annotations

from copy import deepcopy
from dataclasses import dataclass
from typing import Generic, Literal, cast

from .codegen import api
from ._graph import Checked, _G
from ._runtime import GraafError, _call, _is_position


@dataclass(frozen=True)
class Occurrence:
    """One arrow in its original revision, including parallel arrows."""

    _revision: object
    _index: int


class Preview:
    """Inspect a proposed source change before saving it."""

    def __init__(self, value: api.Preview):
        self._value = value

    def source(self) -> str:
        """Return the candidate text."""
        return self._value["source"]

    def is_rewrite(self) -> bool:
        """Did producing this text require formatting the entire graph?"""
        return self._value["is_rewrite"]


class Syntax:
    """Token ranges in UTF-8 bytes. The end of each range is exclusive."""

    def __init__(self, doc: _Revision[api.Graph | api.Dag | api.Multigraph]):
        self._doc = doc
        self.body = doc._located["body"]
        self.arrows = doc._located["arrows"].copy()
        self.statements = doc._located["statements"].copy()
        self.strings = doc._located["strings"].copy()
        self.comments = doc._located["comments"].copy()

    def _at(self, index: int) -> api.Token:
        return api.syntax_at(self._doc.source(), index, schema=self._doc._schema, document=self._doc._name)

    def key_for(self, index: int) -> api.Span | None:
        """Find the key of a value starting at this byte."""
        return self._at(index)["key"]

    def group_key(self, index: int) -> api.Span | None:
        """Find the name of the group opening at this byte."""
        return self._at(index)["group_key"]

    def declaration(self, index: int) -> api.Declaration | None:
        """Find the compact field declaration starting here."""
        return self._at(index)["declaration"]


class _Revision(Generic[_G]):
    def __init__(self, document: str, source: str, schema: api.SchemaName, *, _change: list[object] | Literal["format"] | None = None):
        self._name = document
        self._schema = schema
        self._revision = object()
        if _change is None:
            self._source = source
            self._located = api.parse_with_spans(source, schema=schema, document=document)
        else:
            result: api.RevisionGraph | api.RevisionDag | api.RevisionMultigraph
            if _change == "format":
                result = api.format_document(source, schema=schema, document=document)
            else:
                result = _call("apply", source=source, edits=_change, schema=schema, document=document)
            self._source, self._located = result["source"], result["located"]
        self._checked = Checked._read(cast(_G, self._located["graph"]), schema, document)

    def source(self) -> str:
        """Return the exact text that was parsed."""
        return self._source

    def checked(self) -> Checked[_G]:
        """Borrow the checked graph in this revision."""
        return self._checked

    def locations(self) -> api.SourceMap:
        """Map field paths to UTF-8 byte ranges."""
        return self._located["locations"].copy()

    def into_parts(self) -> tuple[str, Checked[_G], api.SourceMap]:
        """Return source, checked graph and locations together."""
        return self.source(), self.checked(), self.locations()

    def has_comments(self) -> bool:
        """Report whether a rewrite would discard comments."""
        return self._located["has_comments"]

    def syntax(self) -> Syntax:
        """Inspect the tokens that belong to this text."""
        return Syntax(self)

    def edge_spans(self, edges: list[int]) -> list[api.Span]:
        """Locate a path's arrows in visit order."""
        if not isinstance(edges, (list, tuple)):
            raise GraafError(self._name, "edges", "expected a list of edge positions")
        spans = []
        for pos, index in enumerate(edges):
            if not _is_position(index):
                raise GraafError(self._name, f"edges[{pos}]", "expected a non-negative position that fits the reader")
            key = f"edges[{index}]"
            span = self._located["locations"].get(key)
            if span is None:
                raise GraafError(self._name, key, "missing edge location")
            spans.append(span)
        return spans

    def edge(self, index: int) -> Occurrence:
        """Identify one arrow by its position in this revision."""
        if not _is_position(index) or index not in self._checked.edge_indices():
            raise GraafError(self._name, f"edges[{index}]", "unknown edge position")
        return Occurrence(self._revision, index)

    def edit(self) -> api.Edit[_G]:
        """Start a batch of changes to the original source."""
        return api.Edit(self)

    def format(self) -> api.Document[_G]:
        """Format this revision and keep its comments and checked graph."""
        return api.Document(self._name, self._source, self._schema, _change="format")

    def preview(self, target: api.Graph | api.Dag | api.Multigraph) -> Preview:
        """Preview a replacement graph without modifying this revision."""
        return Preview(api.preview(self._source, target, schema=self._schema, document=self._name))


class _Batch(Generic[_G]):
    def __init__(self, document: _Revision[_G]):
        self._doc = document
        self._changes: list[object] = []

    def _index(self, occurrence: Occurrence) -> int:
        if occurrence._revision is not self._doc._revision:
            raise GraafError(self._doc._name, f"edges[{occurrence._index}]", "arrow belongs to another revision")
        return occurrence._index

    def _push(self, change: object) -> None:
        self._changes.append(deepcopy(change))

    def apply(self) -> api.Document[_G]:
        """Check all changes together. The original source stays intact on failure."""
        doc = self._doc
        return api.Document(doc._name, doc.source(), doc._schema, _change=self._changes)
