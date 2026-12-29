# Graaf for Python

Read a graph into typed dictionaries and check what every route guarantees.
The wheel includes the Rust reader, type annotations, `py.typed` and the
language guides in `graaf_lang/guides/`.

With CPython 3.10+ and Rust installed, run `python -m pip install .` at the
repository root. The distribution is called `graaf-lang`. Import `graaf_lang`.

Use `load(path)` for files, `loads(text)` for strings and `dumps(graph)` for
checked output. `parse` and `format` are also available. Pass a filename as
`document=` when reading a buffer. Catch `GraafError` to inspect `path`,
`span` and the failing `route`.

<!-- Generated from the Rust registry by scripts/bindings/generate.py -->
## Find a route around review

The graph is a valid DAG. One shortcut lets a path reach `ship` without
visiting `review`. A checkpoint claim finds that path.

```python
import graaf_lang as graaf

source = """Dag {
    entry: start
    start: Node
    review: Node
    ship: Node
    start -> review -> ship
    start -> ship
}"""
graph = graaf.loads(source, schema="Dag")
claim: graaf.Claim = {
    "kind": "checkpoint", "from": "start", "through": "review", "to": "ship"
}
verdict = graaf.prove(graph, claim, schema="Dag")
if verdict["status"] == "counterexample":
    print(" -> ".join(verdict["trace"]["path"]["nodes"]))

edits: list[graaf.Edit] = [{"op": "disconnect", "index": 2}]
fixed = graaf.edit(source, edits, schema="Dag")
checked = graaf.loads(fixed, schema="Dag")
print(graaf.prove(checked, claim, schema="Dag")["status"])
```

The first check prints `start -> ship`. The second prints `proven`.
The edit removed only the third arrow, which has index 2.

## API reference

Every operation uses the schema selected by the caller. The default is `Graph`.
Use `Dag` to require a reachable acyclic graph with unique endpoint pairs.
Use `Multigraph` for structural links, parallel edges and isolated nodes.
Node arguments are IDs. Edge indices start at zero and follow declaration order.
A selection keeps the specified edge indices. An empty selection keeps no arrows.

For calls on a document or graph, add `schema=` and `document=` as keyword arguments.

| Call | What it does |
| --- | --- |
| `schemas()` | List the graph schemas registered by this host. |
| `schema(name)` | Return the registered vocabulary, field names and rules without reading a graph. |
| `json_schema(name)` | Return the JSON Schema for the serialized graph, including its x-graaf rules. |
| `is_identifier(name)` | Check whether a name can be written as one Graaf identifier. |
| `resolve_field(field)` | Resolve a field name or alias to its compact declaration, if it has one. |
| `is_reserved(field, key)` | Check whether metadata would overwrite a required part of a field declaration. |
| `supports_dot(kind)` | Check whether a named arrow can use the source.kind spelling. |
| `check_endpoints(kind, source_kind, target_kind)` | Check a named arrow's endpoint constraints. Check the full graph for host-specific rules. |
| `suggest_edges(*, source_kind=None, target_kind=None)` | List arrows compatible with the endpoint kinds known so far. Omit a kind to leave it open. |
| `expected(prefix)` | Suggest what can follow the text up to the cursor. An absent result means no suggestion. |
| `parse(source)` | Read a graph with reference and policy checks. The selected schema must match the header. |
| `parse_with_spans(source)` | Read a graph with a source map. All ranges count UTF-8 bytes and exclude the end. |
| `syntax_at(source, index)` | Look up a key, group or type declaration at its starting UTF-8 byte offset. |
| `check(graph)` | Return the graph after rechecking the caller's changes. |
| `edge_spans(source, edges)` | Find UTF-8 byte ranges for the arrows of a path in this source revision. |
| `node_at(graph, index)` | Return the node ID at a zero-based position or no ID for a missing position. |
| `format(graph)` | Write formatted Graaf text after checking the graph. Use an edit to keep comments. |
| `node_text(node)` | Format one node declaration without surrounding indentation. |
| `edge_text(edge)` | Format a single arrow with its endpoints and metadata. |
| `data_text(value)` | Write a literal value using Graaf string escaping and record syntax. |
| `edit(source, edits)` | Apply changes together against the original text. A failure returns no partial document. |
| `preview(source, graph)` | Preview a replacement graph. Review the text before saving if is_rewrite is true. |
| `field_path(parts)` | Encode literal keys and list indices as a single source map path. |
| `requirement(node, outcome)` | Make a checked node.outcome reference from two Graaf identifiers. |
| `requirement_parts(reference)` | Split a checked requirement into its node ID and outcome name. |
| `outcomes(graph)` | List possible results for each arrow. An unknown result is null and a structural link has no results. |
| `index_bytes(graph)` | Count the bytes used by the Rust adjacency index for this graph. |
| `reachability_from(graph, root)` | Find a tree that reaches every node from the root ID. A disconnected node is an error. |
| `verify_reachability(graph, root, tree)` | Check a reachability certificate against the current graph and root ID. |
| `compare(graph, after, *, renames=None, claims=None)` | Compare checked revisions. Supply ID renames explicitly and ask the same policy questions of both graphs. |
| `compare_by(graph, after, identity)` | Pair nodes by a unique string at a JSON pointer such as /meta/key in each node. |
| `node_index(graph, node, *, selection=None)` | Look up the zero-based declaration position of a node ID. |
| `successors(graph, node, *, selection=None)` | List outgoing arrows in source order. Parallel arrows keep separate indices. |
| `predecessors(graph, node, *, selection=None)` | List incoming arrows in source order, including their original indices. |
| `reachable_from(graph, start, *, selection=None)` | List all nodes reachable from the starting ID, including the start. |
| `shortest_path(graph, start, target, *, selection=None)` | Find a shortest path between two node IDs. The result is absent if no path exists. |
| `dominates(graph, start, checkpoint, target, *, selection=None)` | Check whether the target is reachable and every path from the start visits the checkpoint. |
| `simple_paths(graph, start, target, max_edges, limit, *, selection=None)` | List simple paths up to the requested length and count. Each path visits a node at most once. |
| `back_edges(graph, root, *, selection=None)` | List depth-first back edges by index. Visit the root first, then the remaining components. |
| `cycle(graph, *, selection=None)` | Return one directed cycle, or no path when the graph is acyclic. |
| `topological_order(graph, *, selection=None)` | Return every node in topological order or a cycle and the field where it closes. |
| `strongly_connected_components(graph, *, selection=None)` | Group nodes that can reach one another. Isolated nodes form their own groups. |
| `prove(graph, claim, *, selection=None)` | Return a policy decision with evidence or a counterexample. Arrival claims require the full graph. |

[Writing Graaf](https://github.com/bosun-ai/graaf-lang/blob/main/docs/format.md) · [Package guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md) · [MIT license](https://github.com/bosun-ai/graaf-lang/blob/main/LICENSE)
