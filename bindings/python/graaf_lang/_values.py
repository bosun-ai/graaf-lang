"""Public values with a richer representation than their JSON form."""

from __future__ import annotations

from dataclasses import dataclass
from typing import TYPE_CHECKING, TypeAlias

if TYPE_CHECKING:
    from .codegen.api import Document
    from ._graph import _G


Json: TypeAlias = "str | bool | int | float | None | list[Json] | dict[str, Json]"
Span: TypeAlias = tuple[int, int]


@dataclass(frozen=True)
class Path:
    """A directed walk with node IDs and original arrow positions in visit order."""

    nodes: list[str]
    edges: list[int]

    def edge_spans(self, doc: Document[_G]) -> list[Span]:
        """Locate each arrow in the original document, in traversal order."""
        return doc.edge_spans(self.edges)
