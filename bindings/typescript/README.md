# Graaf for TypeScript

Graaf is a typed language for writing and checking graphs in plain text.

A **graph** shows how things connect, from steps in a workflow to calls between functions.
In `start -> review -> ship`, the steps are **nodes** and the arrows are **edges**.

Tell Graaf that every path from `start` to `ship` must go through `review`.
If an agent adds `start -> ship`, Graaf shows you the shortcut before you run
the workflow.

<!-- End of the introduction from src/intro.md -->

## Install

```sh
npm install @bosun-ai/graaf-lang
```

Use Node 22 or later, or a modern browser. The package includes TypeScript
declarations. In a browser, serve the `.wasm` file next to the JavaScript.

[TypeScript guide and source build](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md#typescript) · Offline guides in `dist/guides/`.

## Highlight Graaf in a web page

The `@bosun-ai/graaf-lang/textmate` export is plain JSON. It loads without the
Graaf WebAssembly module. To try it with [Shiki](https://shiki.style/), install
`shiki` in your application and register the grammar once.

```ts
import graaf from "@bosun-ai/graaf-lang/textmate" with { type: "json" };
import { createHighlighter } from "shiki";

const highlighter = await createHighlighter({
    langs: [graaf],
    themes: ["github-dark"],
});
const html = highlighter.codeToHtml("Plan { a: Start b: Stop a -> b }", {
    lang: "graaf",
    theme: "github-dark",
});
```

Use `graaf` as the language on Markdown fences. In a TextMate client, load
[the grammar](https://github.com/bosun-ai/graaf-lang/blob/main/grammars/graaf.tmLanguage.json)
with scope `source.graaf` and associate it with `.graaf` files.

<!-- Generated from the Rust registry by scripts/bindings/generate.py -->
By [Timon Vonk](https://github.com/timonv) and [Bosun.ai](https://github.com/bosun-ai).

## Find a route around review

The example checks the review rule twice, before and after removing the shortcut.

```ts
import { Document, type Claim } from "@bosun-ai/graaf-lang";

const source = `Dag {
    entry: start
    start: Node
    review: Node
    ship: Node
    start -> review -> ship
    start -> ship
}`;
const doc = Document.parse("release.graaf", source, { schema: "Dag" });
const claim: Claim = { kind: "checkpoint", from: "start", through: "review", to: "ship" };
const verdict = doc.checked().analysis().prove(claim);
if (verdict.status === "counterexample") {
    console.log(verdict.trace.path.nodes.join(" -> "));
}

const edit = doc.edit();
edit.disconnect(doc.edge(2));
const fixed = edit.apply();
console.log(fixed.checked().analysis().prove(claim).status);
```

The example prints `start -> ship`. After the edit removes that shortcut,
the same claim returns `proven`. The original document still has all three arrows.
Compare the [Rust example](https://github.com/bosun-ai/graaf-lang/blob/main/bindings/src/catalog/checkpoint.rs).

## Define your own graph

A [Graaf schema](https://github.com/bosun-ai/graaf-lang/blob/main/docs/schema-files.md) is a graph too.
Save [codebase.schema.graaf](https://github.com/bosun-ai/graaf-lang/blob/main/examples/schema/codebase.schema.graaf)
and [example.graaf](https://github.com/bosun-ai/graaf-lang/blob/main/examples/schema/example.graaf) together.
This program checks the file and prints `declares`. Change `42` to `-1` to see a type error.

```ts
import { readFile } from "node:fs/promises";
import { Schema } from "@bosun-ai/graaf-lang";

const schema = await Schema.load("codebase.schema.graaf");
const source = await readFile("example.graaf", "utf8");
const graph = schema.parse("example.graaf", source);
console.log(graph.edges[1].kind);
```

A loaded schema returns a snapshot with nodes, edges and outgoing links.
A `SchemaDocument` is read-only. Its checked value is the same kind of snapshot.
For analysis, edits and comparisons, use a built-in or registered graph type.

If an integer exceeds JavaScript’s safe range, `parse` and `parseWithSpans` report its field and byte range.
Use `format` to keep the value as text.

To [compare two project schemas](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md#compare-project-schemas),
supply the same example files to both. The report locates changed declarations and any rejected values.

## API reference

For built-in graphs choose `Graph` (the default), `Dag` or `Multigraph` when you read or check data.
A document for a registered graph keeps its schema and path. Its checked graph creates an analysis view.
Editing gives you a new revision. Ask that revision for fresh arrow handles.

Use `import * as graaf from "@bosun-ai/graaf-lang"`. Set `schema` and `document` in `options`. For `suggestEdges`, use `sourceKind` and `targetKind`. For `compare`, use `renames` and `claims`.
Use `const checked = doc.checked()`, `const view = checked.analysis()` and `const edit = doc.edit()`.

In the tables, `schema` is the loaded `Schema` from the example.
`info` is the `SchemaInfo` for a registered graph type.

Queries take node IDs. Node and edge positions start at zero and follow declaration order.
A selection narrows the current view. An empty list keeps no arrows.
Positions in paths still refer to the original graph.

### Read and write

| Rust | Package | What it does |
| --- | --- | --- |
| `graaf::expected` | `graaf.expected(prefix, options?)` | Suggest what can follow the text up to the cursor. An absent result means no suggestion. |
| `graaf::from_file` | `await graaf.fromFile(file, options?)` | Read a UTF-8 file and check it against the graph schema. |
| `graaf::from_str` | `graaf.fromStr(source, options?)` | Read a graph with reference and policy checks. The selected schema must match the header. |
| `graaf::from_str_at` | `graaf.fromStrAt(path, source, options?)` | Read a named string and keep its path in diagnostics. |
| `graaf::from_str_with_spans` | `graaf.fromStrWithSpans(source, options?)` | Read a graph with a source map. All ranges count UTF-8 bytes and exclude the end. |
| `graaf::schema_for!` | `graaf.schemaFor(name)` | Return the registered vocabulary, field names and rules without reading a graph. |
| `graaf::to_string` | `graaf.toString(graph, options?)` | Write formatted Graaf text after checking the graph. Use an edit to keep comments. |
| `graaf::to_writer` | `await graaf.toWriter(writer, graph, options?)` | Check and format the whole graph before writing any text. |
| `Registry::schemas` | `graaf.schemas()` | List the graph schemas registered by this host. |
| `graaf_schemars::schema_for` | `graaf.schemars.schemaFor(name)` | Return the JSON Schema for the serialized graph, including its x-graaf rules. |
| `graaf_schema::is_identifier` | `graaf.schema.isIdentifier(name, options?)` | Check whether a name can be written as one Graaf identifier. |
| `graaf_format::data_text` | `graaf.format.dataText(value, options?)` | Write a literal value using Graaf string escaping and record syntax. |
| `graaf_format::edge_text` | `graaf.format.edgeText(edge, options?)` | Format a single arrow with its endpoints and metadata. |
| `graaf_format::node_text` | `graaf.format.nodeText(node, options?)` | Format one node declaration without surrounding indentation. |
| `graaf_format::with_syntax` | `graaf.format.withSyntax(source, options?)` | Read the checked graph, field ranges and syntax together. |

### Load a project schema

| Rust | Package | What it does |
| --- | --- | --- |
| `Schema::definition` | `schema.definition` | Get an editable copy of the kinds, relations and rules. |
| `Schema::expected` | `schema.expected(prefix)` | Suggest compatible arrows or target IDs at the cursor. |
| `Schema::format` | `schema.format(document, source)` | Check a graph before formatting it as Graaf text. |
| `Schema::from_json_at` | `graaf.Schema.fromJsonAt(document, source)` | Check a JSON string or an edited definition and return a new schema. |
| `Schema::from_str_at` | `graaf.Schema.fromStrAt(document, source)` | Check a Schema document and keep the path on every error. |
| `Schema::from_str_with_spans` | `graaf.Schema.fromStrWithSpans(document, source)` | Check a schema and locate its declarations in the same read. |
| `Schema::load` | `await graaf.Schema.load(path)` | Read and check a UTF-8 schema file. Keep the result to parse more than one graph. |
| `Schema::name` | `schema.name` | Get the graph name expected before the opening brace. |
| `Schema::parse` | `schema.parse(document, source)` | Read a graph and check its payloads, endpoints and graph rules. |
| `Schema::parse_with_spans` | `schema.parseWithSpans(document, source)` | Return the checked graph and UTF-8 byte ranges for its fields. |
| `Schema::suggest_edges` | `schema.suggestEdges(options?)` | List compatible arrow names once, keeping the declared source and target pairs together. |
| `Schema::to_string` | `schema.toString()` | Write the schema itself as a Graaf document. |

### Inspect a registered graph type

| Rust | Package | What it does |
| --- | --- | --- |
| `SchemaInfo::suggest_edges` | `info.suggestEdges(options?)` | List arrows compatible with the endpoint kinds known so far. Omit a kind to leave it open. |
| `FieldSet::resolve` | `fields.resolve(field)` | Resolve a field name or alias to its compact declaration, if it has one. |
| `Declaration::is_reserved` | `declaration.isReserved(key)` | Check whether metadata would overwrite a required part of a field declaration. |
| `EdgeVariant::accepts_source` | `variant.acceptsSource(sourceKind)` | Check whether an arrow may leave a node of this kind. |
| `EdgeVariant::accepts_target` | `variant.acceptsTarget(targetKind)` | Check whether an arrow may enter a node of this kind. |
| `EdgeVariant::check` | `variant.check(sourceKind, targetKind)` | Check a named arrow's endpoint constraints. Check the full graph for host-specific rules. |
| `EdgeVariant::supports_dot` | `variant.supportsDot()` | Check whether a named arrow can use the source.kind spelling. |
| `Segment::ends` | `segment.ends(path)` | Check whether this segment ends a field path. |
| `Segment::path` | `graaf.Segment.path(parts)` | Encode literal keys and list indices as a single source map path. |
| `Segment::push` | `segment.push(path)` | Append a literal key or index and return the resulting path. |
| `Requirement::from_str` | `graaf.Requirement.fromStr(reference)` | Split a checked requirement into its node ID and outcome name. |
| `Requirement::new` | `graaf.Requirement.new(node, outcome)` | Make a checked node.outcome reference from two Graaf identifiers. |
| `Requirement::node` | `fact.node()` | The ID of the node that produces the required result. |
| `Requirement::port` | `fact.port()` | The result required from the latest visit to the producer. |
| `Requirements::from_str` | `graaf.Requirements.fromStr(value)` | Read one checked requirement for use as a scalar or in a conjunction. |

### Query a checked graph

| Rust | Package | What it does |
| --- | --- | --- |
| `Checked::edge_indices` | `checked.edgeIndices()` | Visit edge positions in declaration order, including parallel edges. |
| `Checked::graph` | `checked.graph()` | Get a copy you can edit without changing the checked graph. |
| `Checked::index_bytes` | `checked.indexBytes()` | Count the bytes used by the Rust adjacency index for this graph. |
| `Checked::links_from` | `checked.linksFrom(position)` | Given a node position, return target positions and arrow positions. |
| `Checked::new` | `graaf.Checked.new(graph, options?)` | Check the supplied graph and return a checked snapshot. |
| `Checked::node_at` | `checked.nodeAt(index)` | Return the node ID at a zero-based position or no ID for a missing position. |
| `Checked::node_indices` | `checked.nodeIndices()` | Visit node positions in declaration order, including isolated nodes. |
| `Checked::outgoing` | `checked.outgoing(source)` | Visit `(target_position, edge)` pairs in declaration order. |
| `Checked::reachability_from` | `checked.reachabilityFrom(root)` | Find a tree that reaches every node from the root ID. A disconnected node is an error. |
| `Analyze::analysis` | `checked.analysis()` | Create a view over every node and edge. |
| `GraphSchema::outcomes` | `checked.outcomes()` | List possible outcomes per arrow. An unknown result has no value. |
| `Analysis::back_edges` | `view.backEdges(root)` | List depth-first back edges by index. Visit the root first, then the remaining components. |
| `Analysis::cycle` | `view.cycle()` | Return one directed cycle, or no path when the graph is acyclic. |
| `Analysis::dominates` | `view.dominates(start, checkpoint, target)` | Check whether the target is reachable and every path from the start visits the checkpoint. |
| `Analysis::node` | `view.node(id)` | Look up a node ID and return its zero-based position. |
| `Analysis::predecessors` | `view.predecessors(target)` | Given a node ID, return source IDs and arrow positions in declaration order. |
| `Analysis::prove` | `view.prove(claim)` | Return a policy decision with evidence or a counterexample. Arrival claims require the full graph. |
| `Analysis::reachable_from` | `view.reachableFrom(start)` | List all nodes reachable from the starting ID, including the start. |
| `Analysis::select` | `view.select(keep)` | Keep only matching edges in a new view. All nodes remain present. |
| `Analysis::shortest_path` | `view.shortestPath(start, target)` | Find a shortest path between two node IDs. The result is absent if no path exists. |
| `Analysis::simple_paths` | `view.simplePaths(start, target, maxEdges, limit)` | List simple paths up to the requested length and count. Each path visits a node at most once. |
| `Analysis::strongly_connected_components` | `view.stronglyConnectedComponents()` | Group nodes that can reach one another. Isolated nodes form their own groups. |
| `Analysis::successors` | `view.successors(sourceId)` | Given a node ID, return target IDs and arrow positions in declaration order. |
| `Analysis::topological_order` | `view.topologicalOrder()` | Return every node in topological order or a cycle and the field where it closes. |
| `Reachability::verify` | `tree.verify(checked, root)` | Check a reachability certificate against the current graph and root ID. |
| `Path::edge_spans` | `path.edgeSpans(doc)` | Find UTF-8 byte ranges for the arrows of a path in this source revision. |

### Edit a document

| Rust | Package | What it does |
| --- | --- | --- |
| `Document::checked` | `doc.checked()` | Get the graph checked against this revision’s text. |
| `Document::edge` | `doc.edge(index)` | Select the edge at a zero-based position in declaration order. |
| `Document::edit` | `doc.edit()` | Start a batch of edits to this revision. |
| `Document::has_comments` | `doc.hasComments()` | Whether a full rewrite could remove authored comments. |
| `Document::into_parts` | `doc.intoParts()` | Get the source, checked graph and locations together. |
| `Document::locations` | `doc.locations()` | Map serialized paths to UTF-8 byte ranges in `source`. |
| `Document::parse` | `graaf.Document.parse(document, source, options?)` | Read a document into an editable revision. |
| `Document::preview` | `doc.preview(target)` | Preview a checked replacement. Inspect a full rewrite before saving. |
| `Document::source` | `doc.source()` | Return the exact text of this revision, including comments and line endings. |
| `Document::syntax` | `doc.syntax()` | Return the tokens and comment ranges that belong to this exact revision. |
| `Edit::apply` | `edit.apply()` | Apply the queued edits together and check the new revision. |
| `Edit::connect` | `edit.connect(edge)` | Append a connection, keeping any existing parallel edges. |
| `Edit::disconnect` | `edit.disconnect(occurrence)` | Remove the selected connection and split its chain if necessary. |
| `Edit::insert` | `edit.insert(node)` | Append a node declaration. |
| `Edit::insert_between` | `edit.insertBetween(occurrence, node, left, right)` | Split one edge by inserting a node and two typed connections. |
| `Edit::remove` | `edit.remove(id)` | Remove a node declaration by ID. |
| `Edit::rename` | `edit.rename(old, replacement)` | Rename a node and its entry, endpoint and requirement references. |
| `Edit::replace_edge` | `edit.replaceEdge(occurrence, edge)` | Change the endpoints, kind or data of the selected connection. |
| `Edit::set` | `edit.set(path, value)` | Replace a data value at a path in the serialized graph. |
| `Preview::is_rewrite` | `preview.isRewrite()` | Return `true` if applying this preview can replace layout and drop comments. |
| `Preview::source` | `preview.source()` | Return the candidate text for display or comparison with the original. |
| `Syntax::declaration` | `syntax.declaration(typeStart)` | Find a compact declaration by the byte position of its type token. |
| `Syntax::group_key` | `syntax.groupKey(brace)` | Locate a short declaration group's name from its opening brace. Comments or whitespace can separate the two. |
| `Syntax::key_for` | `syntax.keyFor(valueStart)` | Locate the key of a value starting at this byte. |

### Compare revisions

| Rust | Package | What it does |
| --- | --- | --- |
| `diff::compare` | `graaf.diff.compare(before, after, options?)` | Compare checked revisions. Supply ID renames explicitly and ask the same policy questions of both graphs. |
| `diff::compare_by` | `graaf.diff.compareBy(before, after, identity)` | Pair nodes by a unique string at a JSON pointer such as /meta/key in each node. |
| `diff::compare_schemas` | `graaf.diff.compareSchemas(before, after, documents)` | Compare declarations and check the supplied documents under both schemas. |
| `diff::Comparison::changes` | `comparison.changes()` | Get the changes in report order. |
| `diff::Comparison::is_empty` | `comparison.isEmpty()` | Return whether the data and all policy statuses are unchanged. |
| `diff::Comparison::policies` | `comparison.policies()` | Get both decisions for every claim in the comparison. |
| `diff::Policy::changed` | `policy.changed()` | Return whether the `Status` variant differs between revisions. |

[Writing Graaf](https://github.com/bosun-ai/graaf-lang/blob/main/docs/format.md) · [Package guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md) · [MIT license](https://github.com/bosun-ai/graaf-lang/blob/main/LICENSE)
