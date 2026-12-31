"""Compare checked graphs. Renames and claims refer to the first graph."""

from __future__ import annotations

from .codegen import api
from .codegen.api import Change as Change, Rename as Rename, Status as Status
from .codegen.api import (
    DocumentCheck as DocumentCheck, DocumentSource as DocumentSource,
    SchemaChange as SchemaChange, SchemaComparison as SchemaComparison, SchemaValue as SchemaValue,
)
from ._graph import Checked, _G
from ._project import Schema
from ._runtime import GraafError


class Policy:
    """A claim evaluated in both revisions."""

    def __init__(self, value: api.Policy):
        self.claim = value["claim"]
        self.before = value["before"]
        self.after = value["after"]

    def changed(self) -> bool:
        """A different trace alone does not change the decision."""
        return self.before["status"] != self.after["status"]


class Comparison:
    """Inspect structural changes and the result of each policy."""

    def __init__(self, result: api.Comparison):
        self._data = result

    def changes(self) -> list[Change]:
        """List graph and payload changes in Rust's comparison order."""
        return self._data["changes"]

    def policies(self) -> list[Policy]:
        """Return each claim with both decisions."""
        return [Policy(item) for item in self._data["policies"]]

    def is_empty(self) -> bool:
        """Check whether the two revisions have any reported differences."""
        return self._data["is_empty"]

    def __str__(self) -> str:
        return self._data["summary"]


def compare_schemas(before: Schema, after: Schema, documents: list[DocumentSource]) -> SchemaComparison:
    """Compare declarations and check the supplied documents under both schemas."""
    return api.schema_compare(before._definition, after._definition, documents)


def _same_schema(before: Checked[_G], after: Checked[_G]) -> None:
    if before._schema != after._schema:
        raise GraafError(after._document, "schema", "comparisons require the same schema")


def compare(before: Checked[_G], after: Checked[_G], *, renames: list[Rename] | None = None,
            claims: list[api.Claim] | None = None) -> Comparison:
    """Compare revisions and check the same policies on both sides."""
    _same_schema(before, after)
    return Comparison(api.compare(before._graph, after._graph, renames=renames, claims=claims,
                       schema=before._schema, document=before._document))


def compare_by(before: Checked[_G], after: Checked[_G], identity: str) -> Comparison:
    """Match nodes by a JSON pointer to a unique string, for example /meta/key."""
    _same_schema(before, after)
    return Comparison(api.compare_by(before._graph, after._graph, identity,
                          schema=before._schema, document=before._document))
