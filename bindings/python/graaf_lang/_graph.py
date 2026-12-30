"""Keep a checked revision and its selections together."""

from __future__ import annotations

from collections.abc import Callable, Sequence
from copy import deepcopy
from typing import Any, Generic, NamedTuple, cast

from typing_extensions import TypeVar

from .codegen import api
from ._runtime import GraafError, _call, _is_position

_G = TypeVar("_G", bound="api.Graph | api.Dag | api.Multigraph", covariant=True)
_T = TypeVar("_T", bound="api.Graph | api.Dag | api.Multigraph")
_E = TypeVar("_E", default="api.Edge | api.StructuralEdge")


class Checked(Generic[_G]):
    """A graph accepted by Rust. Use graph() to get a separate, editable value."""

    def __init__(self) -> None:
        raise TypeError("Use Checked.new(graph) or read a document")

    @staticmethod
    def new(graph: _T, *, schema: api.SchemaName = "Graph", document: str = "<memory>") -> Checked[_T]:
        """Run reference, schema and policy checks before exposing any queries."""
        checked = api.check(graph, schema=schema, document=document)
        return Checked._read(cast(_T, checked), schema, document)

    @staticmethod
    def _read(graph: _T, schema: api.SchemaName, document: str) -> Checked[_T]:
        value: Checked[_T] = object.__new__(Checked)
        value._graph = graph
        value._schema = schema
        value._document = document
        return value

    _graph: _G
    _schema: api.SchemaName
    _document: str

    def graph(self) -> _G:
        """Return a copy. Changing it cannot invalidate an existing analysis."""
        return deepcopy(self._graph)

    def analysis(self) -> api.Analysis:
        """Start a query over all arrows in this graph."""
        return api.Analysis(self)

    def node_indices(self) -> range:
        """Iterate node positions in declaration order."""
        return range(len(self._graph["nodes"]))

    def edge_indices(self) -> range:
        """Iterate arrow positions in declaration order."""
        return range(len(self._graph["edges"]))

    def node_at(self, index: int) -> str | None:
        """Look up the ID at a declaration position."""
        if not _is_position(index):
            raise GraafError(self._document, "index", "expected a non-negative position that fits the reader")
        nodes = self._graph["nodes"]
        return nodes[index]["id"] if index < len(nodes) else None

    def links_from(self, source: int) -> list[api.IndexedLink]:
        """Get both target and arrow positions from a node position."""
        return api.links_from(self._graph, source, schema=self._schema, document=self._document)

    def outgoing(self, source: int) -> list[tuple[int, api.Edge | api.StructuralEdge]]:
        """Pair each target position with the corresponding arrow."""
        edges = self._graph["edges"]
        return [(link["node"], deepcopy(edges[link["edge"]])) for link in self.links_from(source)]

    def index_bytes(self) -> int:
        """Count bytes used by Rust's adjacency index."""
        return api.index_bytes(self._graph, schema=self._schema, document=self._document)

    def outcomes(self) -> list[list[str] | None]:
        """Return possible outcomes for each arrow, or None when unknown."""
        return api.outcomes(self._graph, schema=self._schema, document=self._document)

    def reachability_from(self, root: str) -> Reachability:
        """Find a certificate that the root reaches every node."""
        tree = api.reachability_from(self._graph, root, schema=self._schema, document=self._document)
        return Reachability(tree["tree_edges"])


class Reachability:
    """A discovery tree that can be stored and verified against another revision."""

    def __init__(self, tree_edges: list[int]) -> None:
        self.tree_edges = tree_edges

    def verify(self, checked: Checked[_G], root: str) -> bool:
        """Check the discovery tree against a graph and starting ID."""
        return api.verify_reachability(checked._graph, root, {"tree_edges": self.tree_edges},
                                       schema=checked._schema, document=checked._document)



def _as_path(value: object, fields: list[str]) -> object:
    """Only turn Rust Path records into objects, even inside policy evidence."""
    if value is None:
        return None
    if not fields:
        return api.Path(**cast(dict[str, Any], value))
    key, *tail = fields
    if key == "*" and isinstance(value, list):
        return [_as_path(item, tail) for item in value]
    if isinstance(value, dict) and key in value:
        value[key] = _as_path(value[key], tail)
    return value


class _Project(NamedTuple):
    document: str
    definition: api.SchemaDefinition
    source: str
    edges: list[api.EdgeInstance]


class _View(Generic[_E]):
    def __init__(self, checked: Checked[api.Graph | api.Dag | api.Multigraph] | _Project,
                 selection: list[int] | None = None) -> None:
        self._checked = checked
        self._selection = selection

    def select(self, keep: list[int] | Callable[[_E], bool]) -> api.Analysis[_E]:
        """Narrow this view by predicate or original edge positions. An empty list keeps none."""
        c = self._checked
        edges = c.edges if isinstance(c, _Project) else c._graph["edges"]
        positions = range(len(edges))
        previous = self._selection
        if callable(keep):
            candidates = positions if previous is None else previous
            selected = [i for i in candidates if keep(cast(_E, deepcopy(edges[i])))]
        else:
            for offset, index in enumerate(keep):
                if type(index) is not int or index not in positions:
                    document = c.document if isinstance(c, _Project) else c._document
                    raise GraafError(document, f"selection[{offset}]", "unknown edge position")
            wanted = set(keep)
            selected = sorted(wanted) if previous is None else [i for i in previous if i in wanted]
        return api.Analysis(self._checked, selected)

    def _query(self, op: str, _paths: list[list[str]] | None = None, **args: object) -> object:
        c = self._checked
        if isinstance(c, _Project):
            result = _call("schema_analysis", schema=None, document=c.document, source=c.source,
                           definition=c.definition, query=op, selection=self._selection, **args)
        else:
            result = _call(op, graph=c._graph, schema=c._schema, document=c._document,
                           selection=self._selection, **args)
        for fields in _paths or ():
            result = _as_path(result, fields)
        return result


class Requirement(str):
    """A checked node.outcome reference. Its string form can be used in a claim."""

    def __new__(cls, reference: str) -> Requirement:
        api.requirement_parts(reference)
        return super().__new__(cls, reference)

    @classmethod
    def new(cls, node: str, outcome: str) -> Requirement:
        """Join two identifiers and check the result."""
        return str.__new__(cls, api.requirement(node, outcome))

    @classmethod
    def from_str(cls, reference: str) -> Requirement:
        """Read a reference and reject missing or malformed names."""
        return cls(reference)

    def node(self) -> str:
        """Return the producer ID."""
        return self.partition(".")[0]

    def port(self) -> str:
        """Return the required outcome."""
        return self.partition(".")[2]


class Requirements:
    """Construct a requires value. Multiple facts use a nonempty list."""

    @staticmethod
    def from_str(value: str) -> api.Requirements:
        """Check a single fact with the Rust requirements reader."""
        return api.requirements(value)


class Segment:
    """A literal key or index in a source map path."""

    def __init__(self, value: api.Segment):
        self._value = value

    def push(self, path: str) -> str:
        """Return the path with this literal key or index appended."""
        return api.push(self._value, path)

    def ends(self, path: str) -> bool:
        """Check whether this segment ends a field path."""
        return api.ends(self._value, path)

    @staticmethod
    def _parts(parts: Sequence[Segment | api.Segment]) -> list[api.Segment]:
        return [part._value if isinstance(part, Segment) else part for part in parts]

    @staticmethod
    def path(parts: Sequence[Segment | api.Segment]) -> str:
        """Encode a path without treating dots inside keys as separators."""
        return api.field_path(Segment._parts(parts))
