# Graaf for Go

Check graph documents with a reusable engine. The module embeds the Rust reader
as WebAssembly, runs without cgo and includes the language guides in `guides/`.

From this directory, use Go 1.25+ and Rust to build the reader and run the example.

```sh
rustup target add wasm32-wasip1
go generate ./...
go run ./example
```

To use this checkout in another project, add a `replace` directive for
`github.com/bosun-ai/graaf-lang/bindings/go` pointing to this directory.
A release tag will include the compiled reader.

Reuse one `Engine` across concurrent calls. Use `errors.As` with `*graaf.Error`
to inspect the document, field and byte offsets. `Graph` stores all three
shipped schemas. The entry is empty for `Multigraph`. `Kind.Data` and metadata
use `json.RawMessage` to preserve numbers and null.

<!-- Generated from the Rust registry by scripts/bindings/generate.py -->
## Find a route around review

The graph is a valid DAG. One shortcut lets a path reach `ship` without
visiting `review`. A checkpoint claim finds that path.

```go
package main

import (
    "context"
    "fmt"
    "log"
    "strings"

    "github.com/bosun-ai/graaf-lang/bindings/go"
)

func main() {
    ctx := context.Background()
    engine, err := graaf.New(ctx)
    if err != nil {
        log.Fatal(err)
    }
    defer engine.Close(ctx)

    text := `Dag {
    entry: start
    start: Node
    review: Node
    ship: Node
    start -> review -> ship
    start -> ship
}`
    opts := graaf.Options{Schema: "Dag"}
    graph, err := engine.Parse(ctx, text, opts)
    if err != nil {
        log.Fatal(err)
    }
    claim := graaf.Claim{Kind: "checkpoint", From: "start", Through: "review", To: "ship"}
    verdict, err := engine.Prove(ctx, graph, claim, opts)
    if err != nil {
        log.Fatal(err)
    }
    if verdict.Status == "counterexample" {
        fmt.Println(strings.Join(verdict.Trace.Path.Nodes, " -> "))
    }

    opts.Selection = []int{0, 1}
    selected, err := engine.Prove(ctx, graph, claim, opts)
    if err != nil {
        log.Fatal(err)
    }
    fmt.Println(selected.Status)
}
```

The first check prints `start -> ship`. The second prints `proven`.
The selection keeps the first two arrows and leaves the original graph intact.

## API reference

Every operation uses the schema selected by the caller. The default is `Graph`.
Use `Dag` to require a reachable acyclic graph with unique endpoint pairs.
Use `Multigraph` for structural links, parallel edges and isolated nodes.
Node arguments are IDs. Edge indices start at zero and follow declaration order.
A selection keeps the specified edge indices. An empty selection keeps no arrows.

Set `Schema`, `Document` and an optional `Selection` on `opts`. A nil selection includes all arrows. Each call returns a result and an error.

| Call | What it does |
| --- | --- |
| `engine.Schemas(ctx)` | List the graph schemas registered by this host. |
| `engine.Schema(ctx, name)` | Return the registered vocabulary, field names and rules without reading a graph. |
| `engine.JSONSchema(ctx, name)` | Return the JSON Schema for the serialized graph, including its x-graaf rules. |
| `engine.IsIdentifier(ctx, name, opts)` | Check whether a name can be written as one Graaf identifier. |
| `engine.ResolveField(ctx, field, opts)` | Resolve a field name or alias to its compact declaration, if it has one. |
| `engine.IsReserved(ctx, field, key, opts)` | Check whether metadata would overwrite a required part of a field declaration. |
| `engine.SupportsDot(ctx, kind, opts)` | Check whether a named arrow can use the source.kind spelling. |
| `engine.CheckEndpoints(ctx, kind, sourceKind, targetKind, opts)` | Check a named arrow's endpoint constraints. Check the full graph for host-specific rules. |
| `engine.SuggestEdges(ctx, sourceKind, targetKind, opts)` | List arrows compatible with the endpoint kinds known so far. Omit a kind to leave it open. |
| `engine.Expected(ctx, source, opts)` | Suggest what can follow the text up to the cursor. An absent result means no suggestion. |
| `engine.Parse(ctx, source, opts)` | Read a graph with reference and policy checks. The selected schema must match the header. |
| `engine.ParseWithSpans(ctx, source, opts)` | Read a graph with a source map. All ranges count UTF-8 bytes and exclude the end. |
| `engine.SyntaxAt(ctx, source, index, opts)` | Look up a key, group or type declaration at its starting UTF-8 byte offset. |
| `engine.Check(ctx, graph, opts)` | Return the graph after rechecking the caller's changes. |
| `engine.EdgeSpans(ctx, source, edges, opts)` | Find UTF-8 byte ranges for the arrows of a path in this source revision. |
| `engine.NodeAt(ctx, graph, index, opts)` | Return the node ID at a zero-based position or no ID for a missing position. |
| `engine.Format(ctx, graph, opts)` | Write formatted Graaf text after checking the graph. Use an edit to keep comments. |
| `engine.NodeText(ctx, node, opts)` | Format one node declaration without surrounding indentation. |
| `engine.EdgeText(ctx, edge, opts)` | Format a single arrow with its endpoints and metadata. |
| `engine.DataText(ctx, value, opts)` | Write a literal value using Graaf string escaping and record syntax. |
| `engine.Edit(ctx, source, edits, opts)` | Apply changes together against the original text. A failure returns no partial document. |
| `engine.Preview(ctx, source, graph, opts)` | Preview a replacement graph. Review the text before saving if is_rewrite is true. |
| `engine.FieldPath(ctx, parts, opts)` | Encode literal keys and list indices as a single source map path. |
| `engine.Requirement(ctx, node, outcome, opts)` | Make a checked node.outcome reference from two Graaf identifiers. |
| `engine.RequirementParts(ctx, reference, opts)` | Split a checked requirement into its node ID and outcome name. |
| `engine.Outcomes(ctx, graph, opts)` | List possible results for each arrow. An unknown result is null and a structural link has no results. |
| `engine.IndexBytes(ctx, graph, opts)` | Count the bytes used by the Rust adjacency index for this graph. |
| `engine.ReachabilityFrom(ctx, graph, root, opts)` | Find a tree that reaches every node from the root ID. A disconnected node is an error. |
| `engine.VerifyReachability(ctx, graph, root, tree, opts)` | Check a reachability certificate against the current graph and root ID. |
| `engine.Compare(ctx, graph, after, renames, claims, opts)` | Compare checked revisions. Supply ID renames explicitly and ask the same policy questions of both graphs. |
| `engine.CompareBy(ctx, graph, after, identity, opts)` | Pair nodes by a unique string at a JSON pointer such as /meta/key in each node. |
| `engine.NodeIndex(ctx, graph, node, opts)` | Look up the zero-based declaration position of a node ID. |
| `engine.Successors(ctx, graph, node, opts)` | List outgoing arrows in source order. Parallel arrows keep separate indices. |
| `engine.Predecessors(ctx, graph, node, opts)` | List incoming arrows in source order, including their original indices. |
| `engine.ReachableFrom(ctx, graph, start, opts)` | List all nodes reachable from the starting ID, including the start. |
| `engine.ShortestPath(ctx, graph, start, target, opts)` | Find a shortest path between two node IDs. The result is absent if no path exists. |
| `engine.Dominates(ctx, graph, start, checkpoint, target, opts)` | Check whether the target is reachable and every path from the start visits the checkpoint. |
| `engine.SimplePaths(ctx, graph, start, target, maxEdges, limit, opts)` | List simple paths up to the requested length and count. Each path visits a node at most once. |
| `engine.BackEdges(ctx, graph, root, opts)` | List depth-first back edges by index. Visit the root first, then the remaining components. |
| `engine.Cycle(ctx, graph, opts)` | Return one directed cycle, or no path when the graph is acyclic. |
| `engine.TopologicalOrder(ctx, graph, opts)` | Return every node in topological order or a cycle and the field where it closes. |
| `engine.StronglyConnectedComponents(ctx, graph, opts)` | Group nodes that can reach one another. Isolated nodes form their own groups. |
| `engine.Prove(ctx, graph, claim, opts)` | Return a policy decision with evidence or a counterexample. Arrival claims require the full graph. |

[Writing Graaf](https://github.com/bosun-ai/graaf-lang/blob/main/docs/format.md) · [Package guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md) · [MIT license](https://github.com/bosun-ai/graaf-lang/blob/main/LICENSE)
