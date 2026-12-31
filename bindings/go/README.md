# Graaf for Go

Graaf is a typed language for writing and checking graphs in plain text.

A **graph** shows how things connect, from steps in a workflow to calls between functions.
In `start -> review -> ship`, the steps are **nodes** and the arrows are **edges**.

Tell Graaf that every path from `start` to `ship` must go through `review`.
If an agent adds `start -> ship`, Graaf shows you the shortcut before you run
the workflow.

<!-- End of the introduction from src/intro.md -->

## Install

```sh
go get github.com/bosun-ai/graaf-lang/bindings/go@latest
```

Use Go 1.25 or later. The module includes the reader, so you can run the
example without Rust or cgo. Reuse an `Engine` across concurrent calls.

[Go guide and source build](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md#go) · Offline guides in `guides/`.

<!-- Generated from the Rust registry by scripts/bindings/generate.py -->
By [Timon Vonk](https://github.com/timonv) and [Bosun.ai](https://github.com/bosun-ai).

## Find a route around review

The example checks the review rule twice, before and after removing the shortcut.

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
    opts := graaf.Options{Schema: graaf.SchemaNameDag}
    doc, err := engine.ParseDocument(ctx, "release.graaf", text, opts)
    if err != nil {
        log.Fatal(err)
    }
    claim := graaf.Claim{Kind: graaf.ClaimKindCheckpoint, From: "start", Through: "review", To: "ship"}
    verdict, err := doc.Checked().Analysis().Prove(ctx, claim)
    if err != nil {
        log.Fatal(err)
    }
    if verdict.Status == graaf.VerdictStatusCounterexample {
        fmt.Println(strings.Join(verdict.Trace.Path.Nodes, " -> "))
    }

    arrow, err := doc.Edge(2)
    if err != nil {
        log.Fatal(err)
    }
    edit := doc.Edit()
    if err := edit.Disconnect(arrow); err != nil {
        log.Fatal(err)
    }
    fixed, err := edit.Apply(ctx)
    if err != nil {
        log.Fatal(err)
    }
    verdict, err = fixed.Checked().Analysis().Prove(ctx, claim)
    if err != nil {
        log.Fatal(err)
    }
    fmt.Println(verdict.Status)
}
```

The example prints `start -> ship`. After the edit removes that shortcut,
the same claim returns `proven`. The original document still has all three arrows.
Compare the [Rust example](https://github.com/bosun-ai/graaf-lang/blob/main/bindings/src/catalog/checkpoint.rs).

## Define your own graph

A [Graaf schema](https://github.com/bosun-ai/graaf-lang/blob/main/docs/schema-files.md) is a graph too.
Save [codebase.schema.graaf](https://github.com/bosun-ai/graaf-lang/blob/main/examples/schema/codebase.schema.graaf)
and [example.graaf](https://github.com/bosun-ai/graaf-lang/blob/main/examples/schema/example.graaf) together.
This program checks the file and prints `declares`. Change `42` to `-1` to see a type error.

```go
package main

import (
    "context"
    "fmt"
    "log"
    "os"

    "github.com/bosun-ai/graaf-lang/bindings/go"
)

func main() {
    ctx := context.Background()
    engine, err := graaf.New(ctx)
    if err != nil {
        log.Fatal(err)
    }
    defer engine.Close(ctx)

    schema, err := engine.Schema().Load(ctx, "codebase.schema.graaf")
    if err != nil {
        log.Fatal(err)
    }
    source, err := os.ReadFile("example.graaf")
    if err != nil {
        log.Fatal(err)
    }
    graph, err := schema.Parse(ctx, "example.graaf", string(source))
    if err != nil {
        log.Fatal(err)
    }
    fmt.Println(graph.Edges[1].Kind)
}
```

A loaded schema returns a snapshot with nodes, edges and outgoing links.
For analysis, edits and comparisons, use a built-in or registered graph type.

To [compare two project schemas](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md#compare-project-schemas),
supply the same example files to both. The report locates changed declarations and any rejected values.

## API reference

For built-in graphs choose `Graph` (the default), `Dag` or `Multigraph` when you read or check data.
A document for a registered graph keeps its schema and path. Its checked graph creates an analysis view.
Editing gives you a new revision. Ask that revision for fresh arrow handles.

Use `graaf.New(ctx)` once, then defer `engine.Close(ctx)`. Set `Schema` and `Document` in `graaf.Options`. Calls that enter Rust return an error as their last result.
Use `checked := doc.Checked()`, `view := checked.Analysis()` and `edit := doc.Edit()`.

In the tables, `schema` is the loaded `Schema` from the example.
`info` is the `SchemaInfo` for a registered graph type.

Queries take node IDs. Node and edge positions start at zero and follow declaration order.
A selection narrows the current view. An empty list keeps no arrows.
Positions in paths still refer to the original graph.

### Read and write

| Rust | Package | What it does |
| --- | --- | --- |
| `graaf::expected` | `engine.Expected(ctx, prefix, opts)` | Suggest what can follow the text up to the cursor. An absent result means no suggestion. |
| `graaf::from_file` | `engine.FromFile(ctx, path, opts)` | Read a UTF-8 file and check it against the graph schema. |
| `graaf::from_str` | `engine.FromStr(ctx, source, opts)` | Read a graph with reference and policy checks. The selected schema must match the header. |
| `graaf::from_str_at` | `engine.FromStrAt(ctx, path, source, opts)` | Read a named string and keep its path in diagnostics. |
| `graaf::from_str_with_spans` | `engine.FromStrWithSpans(ctx, source, opts)` | Read a graph with a source map. All ranges count UTF-8 bytes and exclude the end. |
| `graaf::schema_for!` | `engine.SchemaFor(ctx, name)` | Return the registered vocabulary, field names and rules without reading a graph. |
| `graaf::to_string` | `engine.ToString(ctx, graph, opts)` | Write formatted Graaf text after checking the graph. Use an edit to keep comments. |
| `graaf::to_writer` | `engine.ToWriter(ctx, writer, graph, opts)` | Check and format the whole graph before writing any text. |
| `Registry::schemas` | `engine.Schemas(ctx)` | List the graph schemas registered by this host. |
| `graaf_schemars::schema_for` | `engine.Schemars().SchemaFor(ctx, name)` | Return the JSON Schema for the serialized graph, including its x-graaf rules. |
| `graaf_schema::is_identifier` | `engine.Schema().IsIdentifier(ctx, name, opts)` | Check whether a name can be written as one Graaf identifier. |
| `graaf_format::data_text` | `engine.Format().DataText(ctx, value, opts)` | Write a literal value using Graaf string escaping and record syntax. |
| `graaf_format::edge_text` | `engine.Format().EdgeText(ctx, edge, opts)` | Format a single arrow with its endpoints and metadata. |
| `graaf_format::node_text` | `engine.Format().NodeText(ctx, node, opts)` | Format one node declaration without surrounding indentation. |
| `graaf_format::with_syntax` | `engine.Format().WithSyntax(ctx, source, opts)` | Read the checked graph, field ranges and syntax together. |

### Load a project schema

| Rust | Package | What it does |
| --- | --- | --- |
| `Schema::definition` | `schema.Definition()` | Get an editable copy of the kinds, relations and rules. |
| `Schema::expected` | `schema.Expected(ctx, prefix)` | Suggest compatible arrows or target IDs at the cursor. |
| `Schema::format` | `schema.Format(ctx, document, source)` | Check a graph before formatting it as Graaf text. |
| `Schema::from_json_at` | `engine.Schema().FromJSONAt(ctx, document, source)` | Read the JSON representation of a Graaf schema, including its endpoint pairs. |
| `Schema::try_from` | `engine.Schema().FromDefinition(ctx, document, definition)` | Check an edited definition and return a new schema. |
| `Schema::from_str_at` | `engine.Schema().FromStrAt(ctx, document, source)` | Check a Schema document and keep the path on every error. |
| `Schema::from_str_with_spans` | `engine.Schema().FromStrWithSpans(ctx, document, source)` | Check a schema and locate its declarations in the same read. |
| `Schema::load` | `engine.Schema().Load(ctx, path)` | Read and check a UTF-8 schema file. Keep the result to parse more than one graph. |
| `Schema::name` | `schema.Name()` | Get the graph name expected before the opening brace. |
| `Schema::parse` | `schema.Parse(ctx, document, source)` | Read a graph and check its payloads, endpoints and graph rules. |
| `Schema::parse_with_spans` | `schema.ParseWithSpans(ctx, document, source)` | Return the checked graph and UTF-8 byte ranges for its fields. |
| `Schema::suggest_edges` | `schema.SuggestEdges(ctx, sourceKind, targetKind)` | List compatible arrow names once, keeping the declared source and target pairs together. |
| `Schema::to_string` | `schema.ToString(ctx)` | Write the schema itself as a Graaf document. |

### Inspect a registered graph type

| Rust | Package | What it does |
| --- | --- | --- |
| `SchemaInfo::suggest_edges` | `info.SuggestEdges(ctx, sourceKind, targetKind)` | List arrows compatible with the endpoint kinds known so far. Omit a kind to leave it open. |
| `FieldSet::resolve` | `fields.Resolve(ctx, field)` | Resolve a field name or alias to its compact declaration, if it has one. |
| `Declaration::is_reserved` | `declaration.IsReserved(ctx, key)` | Check whether metadata would overwrite a required part of a field declaration. |
| `EdgeVariant::accepts_source` | `variant.AcceptsSource(ctx, sourceKind)` | Check whether an arrow may leave a node of this kind. |
| `EdgeVariant::accepts_target` | `variant.AcceptsTarget(ctx, targetKind)` | Check whether an arrow may enter a node of this kind. |
| `EdgeVariant::check` | `variant.Check(ctx, sourceKind, targetKind)` | Check a named arrow's endpoint constraints. Check the full graph for host-specific rules. |
| `EdgeVariant::supports_dot` | `variant.SupportsDot(ctx)` | Check whether a named arrow can use the source.kind spelling. |
| `Segment::ends` | `segment.Ends(ctx, engine, path, opts)` | Check whether this segment ends a field path. |
| `Segment::path` | `engine.Segment().Path(ctx, parts, opts)` | Encode literal keys and list indices as a single source map path. |
| `Segment::push` | `segment.Push(ctx, engine, path, opts)` | Append a literal key or index and return the resulting path. |
| `Requirement::from_str` | `engine.RequirementFromStr(ctx, reference, opts)` | Split a checked requirement into its node ID and outcome name. |
| `Requirement::new` | `engine.NewRequirement(ctx, node, outcome, opts)` | Make a checked node.outcome reference from two Graaf identifiers. |
| `Requirement::node` | `fact.Node()` | The ID of the node that produces the required result. |
| `Requirement::port` | `fact.Port()` | The result required from the latest visit to the producer. |
| `Requirements::from_str` | `engine.RequirementsFromStr(ctx, value, opts)` | Read one checked requirement for use as a scalar or in a conjunction. |

### Query a checked graph

| Rust | Package | What it does |
| --- | --- | --- |
| `Checked::edge_indices` | `checked.EdgeIndices()` | Visit edge positions in declaration order, including parallel edges. |
| `Checked::graph` | `checked.Graph()` | Get a copy you can edit without changing the checked graph. |
| `Checked::index_bytes` | `checked.IndexBytes(ctx)` | Count the bytes used by the Rust adjacency index for this graph. |
| `Checked::links_from` | `checked.LinksFrom(ctx, position)` | Given a node position, return target positions and arrow positions. |
| `Checked::new` | `engine.NewChecked(ctx, graph, opts)` | Check the supplied graph and return a checked snapshot. |
| `Checked::node_at` | `checked.NodeAt(ctx, index)` | Return the node ID at a zero-based position or no ID for a missing position. |
| `Checked::node_indices` | `checked.NodeIndices()` | Visit node positions in declaration order, including isolated nodes. |
| `Checked::outgoing` | `checked.Outgoing(ctx, source)` | Visit `(target_position, edge)` pairs in declaration order. |
| `Checked::reachability_from` | `checked.ReachabilityFrom(ctx, root)` | Find a tree that reaches every node from the root ID. A disconnected node is an error. |
| `Analyze::analysis` | `checked.Analysis()` | Create a view over every node and edge. |
| `GraphSchema::outcomes` | `checked.Outcomes(ctx)` | List possible outcomes per arrow. An unknown result has no value. |
| `Analysis::back_edges` | `view.BackEdges(ctx, root)` | List depth-first back edges by index. Visit the root first, then the remaining components. |
| `Analysis::cycle` | `view.Cycle(ctx)` | Return one directed cycle, or no path when the graph is acyclic. |
| `Analysis::dominates` | `view.Dominates(ctx, start, checkpoint, target)` | Check whether the target is reachable and every path from the start visits the checkpoint. |
| `Analysis::node` | `view.Node(ctx, id)` | Look up a node ID and return its zero-based position. |
| `Analysis::predecessors` | `view.Predecessors(ctx, target)` | Given a node ID, return source IDs and arrow positions in declaration order. |
| `Analysis::prove` | `view.Prove(ctx, claim)` | Return a policy decision with evidence or a counterexample. Arrival claims require the full graph. |
| `Analysis::reachable_from` | `view.ReachableFrom(ctx, start)` | List all nodes reachable from the starting ID, including the start. |
| `Analysis::select` | `view.Select(indices)` | Keep only matching edges in a new view. All nodes remain present. |
| `Analysis::shortest_path` | `view.ShortestPath(ctx, start, target)` | Find a shortest path between two node IDs. The result is absent if no path exists. |
| `Analysis::simple_paths` | `view.SimplePaths(ctx, start, target, maxEdges, limit)` | List simple paths up to the requested length and count. Each path visits a node at most once. |
| `Analysis::strongly_connected_components` | `view.StronglyConnectedComponents(ctx)` | Group nodes that can reach one another. Isolated nodes form their own groups. |
| `Analysis::successors` | `view.Successors(ctx, sourceID)` | Given a node ID, return target IDs and arrow positions in declaration order. |
| `Analysis::topological_order` | `view.TopologicalOrder(ctx)` | Return every node in topological order or a cycle and the field where it closes. |
| `Reachability::verify` | `tree.Verify(ctx, checked, root)` | Check a reachability certificate against the current graph and root ID. |
| `Path::edge_spans` | `path.EdgeSpans(ctx, doc)` | Find UTF-8 byte ranges for the arrows of a path in this source revision. |

### Edit a document

| Rust | Package | What it does |
| --- | --- | --- |
| `Document::checked` | `doc.Checked()` | Get the graph checked against this revision’s text. |
| `Document::edge` | `doc.Edge(index)` | Select the edge at a zero-based position in declaration order. |
| `Document::edit` | `doc.Edit()` | Start a batch of edits to this revision. |
| `Document::has_comments` | `doc.HasComments()` | Whether a full rewrite could remove authored comments. |
| `Document::into_parts` | `doc.IntoParts()` | Get the source, checked graph and locations together. |
| `Document::locations` | `doc.Locations()` | Map serialized paths to UTF-8 byte ranges in `source`. |
| `Document::parse` | `engine.ParseDocument(ctx, document, source, opts)` | Read a document into an editable revision. |
| `Document::preview` | `doc.Preview(ctx, target)` | Preview a checked replacement. Inspect a full rewrite before saving. |
| `Document::source` | `doc.Source()` | Return the exact text of this revision, including comments and line endings. |
| `Document::syntax` | `doc.Syntax()` | Return the tokens and comment ranges that belong to this exact revision. |
| `Edit::apply` | `edit.Apply(ctx)` | Apply the queued edits together and check the new revision. |
| `Edit::connect` | `edit.Connect(edge)` | Append a connection, keeping any existing parallel edges. |
| `Edit::disconnect` | `edit.Disconnect(occurrence)` | Remove the selected connection and split its chain if necessary. |
| `Edit::insert` | `edit.Insert(node)` | Append a node declaration. |
| `Edit::insert_between` | `edit.InsertBetween(occurrence, node, left, right)` | Split one edge by inserting a node and two typed connections. |
| `Edit::remove` | `edit.Remove(id)` | Remove a node declaration by ID. |
| `Edit::rename` | `edit.Rename(old, replacement)` | Rename a node and its entry, endpoint and requirement references. |
| `Edit::replace_edge` | `edit.ReplaceEdge(occurrence, edge)` | Change the endpoints, kind or data of the selected connection. |
| `Edit::set` | `edit.Set(path, value)` | Replace a data value at a path in the serialized graph. |
| `Preview::is_rewrite` | `preview.IsRewrite()` | Return `true` if applying this preview can replace layout and drop comments. |
| `Preview::source` | `preview.Source()` | Return the candidate text for display or comparison with the original. |
| `Syntax::declaration` | `syntax.Declaration(ctx, typeStart)` | Find a compact declaration by the byte position of its type token. |
| `Syntax::group_key` | `syntax.GroupKey(ctx, brace)` | Locate a short declaration group's name from its opening brace. Comments or whitespace can separate the two. |
| `Syntax::key_for` | `syntax.KeyFor(ctx, valueStart)` | Locate the key of a value starting at this byte. |

### Compare revisions

| Rust | Package | What it does |
| --- | --- | --- |
| `diff::compare` | `engine.Diff().Compare(ctx, before, after, renames, claims)` | Compare checked revisions. Supply ID renames explicitly and ask the same policy questions of both graphs. |
| `diff::compare_by` | `engine.Diff().CompareBy(ctx, before, after, identity)` | Pair nodes by a unique string at a JSON pointer such as /meta/key in each node. |
| `diff::compare_schemas` | `engine.Diff().CompareSchemas(ctx, before, after, documents)` | Compare declarations and check the supplied documents under both schemas. |
| `diff::Comparison::changes` | `comparison.Changes` | Get the changes in report order. |
| `diff::Comparison::is_empty` | `comparison.IsEmpty` | Return whether the data and all policy statuses are unchanged. |
| `diff::Comparison::policies` | `comparison.Policies` | Get both decisions for every claim in the comparison. |
| `diff::Policy::changed` | `policy.Changed()` | Return whether the `Status` variant differs between revisions. |

[Writing Graaf](https://github.com/bosun-ai/graaf-lang/blob/main/docs/format.md) · [Package guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md) · [MIT license](https://github.com/bosun-ai/graaf-lang/blob/main/LICENSE)
