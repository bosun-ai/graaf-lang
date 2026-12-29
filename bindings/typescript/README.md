# Graaf for TypeScript

Catch missing references and inspect paths in Node 22+ or a browser. The ESM
package includes the Rust reader compiled to WebAssembly, TypeScript declarations
and the language guides in `dist/guides/`.

[Build a tarball from this checkout](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md#typescript)
and install it with `npm install /path/to/graaf-lang-0.1.0.tgz`, using your
archive's version. In a browser, serve the adjacent WASM file with the JavaScript.

Use TypeScript 5.4+ and a literal `schema` for a precise return type. A schema
chosen at runtime can return a structural graph. Check `"entry" in graph`
before using its entry. `GraafError` includes the document, field and UTF-8 byte
ranges. Store large integer identifiers as strings to keep their exact values.

<!-- Generated from the Rust registry by scripts/bindings/generate.py -->
## Find a route around review

The graph is a valid DAG. One shortcut lets a path reach `ship` without
visiting `review`. A checkpoint claim finds that path.

```ts
import { edit, parse, prove, type Claim } from "graaf-lang";

const source = `Dag {
    entry: start
    start: Node
    review: Node
    ship: Node
    start -> review -> ship
    start -> ship
}`;
const options = { schema: "Dag" } as const;
const graph = parse(source, options);
const claim: Claim = { kind: "checkpoint", from: "start", through: "review", to: "ship" };
const verdict = prove(graph, claim, options);
if (verdict.status === "counterexample") {
    console.log(verdict.trace.path.nodes.join(" -> "));
}

const fixed = edit(source, [{ op: "disconnect", index: 2 }], options);
const checked = parse(fixed, options);
console.log(prove(checked, claim, options).status);
```

The first check prints `start -> ship`. The second prints `proven`.
The edit removed only the third arrow, which has index 2.

## API reference

Every operation uses the schema selected by the caller. The default is `Graph`.
Use `Dag` to require a reachable acyclic graph with unique endpoint pairs.
Use `Multigraph` for structural links, parallel edges and isolated nodes.
Node arguments are IDs. Edge indices start at zero and follow declaration order.
A selection keeps the specified edge indices. An empty selection keeps no arrows.

Pass `schema` and `document` in `options`. Queries also take `selection` there. For `suggestEdges`, pass `sourceKind` and `targetKind`. For `compare`, use `renames` and `claims`.

| Call | What it does |
| --- | --- |
| `schemas()` | List the graph schemas registered by this host. |
| `schema(name)` | Return the registered vocabulary, field names and rules without reading a graph. |
| `jsonSchema(name)` | Return the JSON Schema for the serialized graph, including its x-graaf rules. |
| `isIdentifier(name, options?)` | Check whether a name can be written as one Graaf identifier. |
| `resolveField(field, options?)` | Resolve a field name or alias to its compact declaration, if it has one. |
| `isReserved(field, key, options?)` | Check whether metadata would overwrite a required part of a field declaration. |
| `supportsDot(kind, options?)` | Check whether a named arrow can use the source.kind spelling. |
| `checkEndpoints(kind, sourceKind, targetKind, options?)` | Check a named arrow's endpoint constraints. Check the full graph for host-specific rules. |
| `suggestEdges(options?)` | List arrows compatible with the endpoint kinds known so far. Omit a kind to leave it open. |
| `expected(source, options?)` | Suggest what can follow the text up to the cursor. An absent result means no suggestion. |
| `parse(source, options?)` | Read a graph with reference and policy checks. The selected schema must match the header. |
| `parseWithSpans(source, options?)` | Read a graph with a source map. All ranges count UTF-8 bytes and exclude the end. |
| `syntaxAt(source, index, options?)` | Look up a key, group or type declaration at its starting UTF-8 byte offset. |
| `check(graph, options?)` | Return the graph after rechecking the caller's changes. |
| `edgeSpans(source, edges, options?)` | Find UTF-8 byte ranges for the arrows of a path in this source revision. |
| `nodeAt(graph, index, options?)` | Return the node ID at a zero-based position or no ID for a missing position. |
| `format(graph, options?)` | Write formatted Graaf text after checking the graph. Use an edit to keep comments. |
| `nodeText(node, options?)` | Format one node declaration without surrounding indentation. |
| `edgeText(edge, options?)` | Format a single arrow with its endpoints and metadata. |
| `dataText(value, options?)` | Write a literal value using Graaf string escaping and record syntax. |
| `edit(source, edits, options?)` | Apply changes together against the original text. A failure returns no partial document. |
| `preview(source, graph, options?)` | Preview a replacement graph. Review the text before saving if is_rewrite is true. |
| `fieldPath(parts, options?)` | Encode literal keys and list indices as a single source map path. |
| `requirement(node, outcome, options?)` | Make a checked node.outcome reference from two Graaf identifiers. |
| `requirementParts(reference, options?)` | Split a checked requirement into its node ID and outcome name. |
| `outcomes(graph, options?)` | List possible results for each arrow. An unknown result is null and a structural link has no results. |
| `indexBytes(graph, options?)` | Count the bytes used by the Rust adjacency index for this graph. |
| `reachabilityFrom(graph, root, options?)` | Find a tree that reaches every node from the root ID. A disconnected node is an error. |
| `verifyReachability(graph, root, tree, options?)` | Check a reachability certificate against the current graph and root ID. |
| `compare(graph, after, options?)` | Compare checked revisions. Supply ID renames explicitly and ask the same policy questions of both graphs. |
| `compareBy(graph, after, identity, options?)` | Pair nodes by a unique string at a JSON pointer such as /meta/key in each node. |
| `nodeIndex(graph, node, options?)` | Look up the zero-based declaration position of a node ID. |
| `successors(graph, node, options?)` | List outgoing arrows in source order. Parallel arrows keep separate indices. |
| `predecessors(graph, node, options?)` | List incoming arrows in source order, including their original indices. |
| `reachableFrom(graph, start, options?)` | List all nodes reachable from the starting ID, including the start. |
| `shortestPath(graph, start, target, options?)` | Find a shortest path between two node IDs. The result is absent if no path exists. |
| `dominates(graph, start, checkpoint, target, options?)` | Check whether the target is reachable and every path from the start visits the checkpoint. |
| `simplePaths(graph, start, target, maxEdges, limit, options?)` | List simple paths up to the requested length and count. Each path visits a node at most once. |
| `backEdges(graph, root, options?)` | List depth-first back edges by index. Visit the root first, then the remaining components. |
| `cycle(graph, options?)` | Return one directed cycle, or no path when the graph is acyclic. |
| `topologicalOrder(graph, options?)` | Return every node in topological order or a cycle and the field where it closes. |
| `stronglyConnectedComponents(graph, options?)` | Group nodes that can reach one another. Isolated nodes form their own groups. |
| `prove(graph, claim, options?)` | Return a policy decision with evidence or a counterexample. Arrival claims require the full graph. |

[Writing Graaf](https://github.com/bosun-ai/graaf-lang/blob/main/docs/format.md) · [Package guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md) · [MIT license](https://github.com/bosun-ai/graaf-lang/blob/main/LICENSE)
