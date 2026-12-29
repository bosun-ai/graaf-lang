# Graaf for Ruby

Read a checked graph as a hash with string keys. The `graaf-lang` gem includes
RBS signatures in `sig/`, the guides in `guides/` and the Rust reader compiled
to WebAssembly. Calls share compiled code and use fresh memory for each graph.

Use Ruby 3.3+ with a compatible `wasmtime` gem. Build from the repository root
with Rust installed.

```sh
rustup target add wasm32-wasip1
sh bindings/build-wasi.sh ruby
cd bindings/ruby
gem build graaf-lang.gemspec
gem install ./graaf-lang-*.gem
```

Use `Graaf.load_file(path)` for a local file or `Graaf.parse(text, document: path)`
for a buffer. `Graaf.format(graph)` rechecks your edits. Rescue `Graaf::Error`
and inspect `document`, `path`, `span` and `route`. Use `String#byteslice` for spans.

<!-- Generated from the Rust registry by scripts/bindings/generate.py -->
## Find a route around review

The graph is a valid DAG. One shortcut lets a path reach `ship` without
visiting `review`. A checkpoint claim finds that path.

```ruby
require "graaf"

source = <<~GRAAF
  Dag {
      entry: start
      start: Node
      review: Node
      ship: Node
      start -> review -> ship
      start -> ship
  }
GRAAF
graph = Graaf.parse(source, schema: "Dag")
claim = {"kind" => "checkpoint", "from" => "start", "through" => "review", "to" => "ship"}
verdict = Graaf.prove(graph, claim, schema: "Dag")
if verdict["status"] == "counterexample"
  puts verdict.dig("trace", "path", "nodes").join(" -> ")
end

edits = [{"op" => "disconnect", "index" => 2}]
fixed = Graaf.edit(source, edits, schema: "Dag")
checked = Graaf.parse(fixed, schema: "Dag")
puts Graaf.prove(checked, claim, schema: "Dag")["status"]
```

The first check prints `start -> ship`. The second prints `proven`.
The edit removed only the third arrow, which has index 2.

## API reference

Every operation uses the schema selected by the caller. The default is `Graph`.
Use `Dag` to require a reachable acyclic graph with unique endpoint pairs.
Use `Multigraph` for structural links, parallel edges and isolated nodes.
Node arguments are IDs. Edge indices start at zero and follow declaration order.
A selection keeps the specified edge indices. An empty selection keeps no arrows.

For calls on a document or graph, add `schema:` and `document:` as keyword arguments.

| Call | What it does |
| --- | --- |
| `Graaf.schemas` | List the graph schemas registered by this host. |
| `Graaf.schema(name)` | Return the registered vocabulary, field names and rules without reading a graph. |
| `Graaf.json_schema(name)` | Return the JSON Schema for the serialized graph, including its x-graaf rules. |
| `Graaf.is_identifier(name)` | Check whether a name can be written as one Graaf identifier. |
| `Graaf.resolve_field(field)` | Resolve a field name or alias to its compact declaration, if it has one. |
| `Graaf.is_reserved(field, key)` | Check whether metadata would overwrite a required part of a field declaration. |
| `Graaf.supports_dot(kind)` | Check whether a named arrow can use the source.kind spelling. |
| `Graaf.check_endpoints(kind, source_kind, target_kind)` | Check a named arrow's endpoint constraints. Check the full graph for host-specific rules. |
| `Graaf.suggest_edges(source_kind: nil, target_kind: nil)` | List arrows compatible with the endpoint kinds known so far. Omit a kind to leave it open. |
| `Graaf.expected(source)` | Suggest what can follow the text up to the cursor. An absent result means no suggestion. |
| `Graaf.parse(source)` | Read a graph with reference and policy checks. The selected schema must match the header. |
| `Graaf.parse_with_spans(source)` | Read a graph with a source map. All ranges count UTF-8 bytes and exclude the end. |
| `Graaf.syntax_at(source, index)` | Look up a key, group or type declaration at its starting UTF-8 byte offset. |
| `Graaf.check(graph)` | Return the graph after rechecking the caller's changes. |
| `Graaf.edge_spans(source, edges)` | Find UTF-8 byte ranges for the arrows of a path in this source revision. |
| `Graaf.node_at(graph, index)` | Return the node ID at a zero-based position or no ID for a missing position. |
| `Graaf.format(graph)` | Write formatted Graaf text after checking the graph. Use an edit to keep comments. |
| `Graaf.node_text(node)` | Format one node declaration without surrounding indentation. |
| `Graaf.edge_text(edge)` | Format a single arrow with its endpoints and metadata. |
| `Graaf.data_text(value)` | Write a literal value using Graaf string escaping and record syntax. |
| `Graaf.edit(source, edits)` | Apply changes together against the original text. A failure returns no partial document. |
| `Graaf.preview(source, graph)` | Preview a replacement graph. Review the text before saving if is_rewrite is true. |
| `Graaf.field_path(parts)` | Encode literal keys and list indices as a single source map path. |
| `Graaf.requirement(node, outcome)` | Make a checked node.outcome reference from two Graaf identifiers. |
| `Graaf.requirement_parts(reference)` | Split a checked requirement into its node ID and outcome name. |
| `Graaf.outcomes(graph)` | List possible results for each arrow. An unknown result is null and a structural link has no results. |
| `Graaf.index_bytes(graph)` | Count the bytes used by the Rust adjacency index for this graph. |
| `Graaf.reachability_from(graph, root)` | Find a tree that reaches every node from the root ID. A disconnected node is an error. |
| `Graaf.verify_reachability(graph, root, tree)` | Check a reachability certificate against the current graph and root ID. |
| `Graaf.compare(graph, after, renames: nil, claims: nil)` | Compare checked revisions. Supply ID renames explicitly and ask the same policy questions of both graphs. |
| `Graaf.compare_by(graph, after, identity)` | Pair nodes by a unique string at a JSON pointer such as /meta/key in each node. |
| `Graaf.node_index(graph, node, selection: nil)` | Look up the zero-based declaration position of a node ID. |
| `Graaf.successors(graph, node, selection: nil)` | List outgoing arrows in source order. Parallel arrows keep separate indices. |
| `Graaf.predecessors(graph, node, selection: nil)` | List incoming arrows in source order, including their original indices. |
| `Graaf.reachable_from(graph, start, selection: nil)` | List all nodes reachable from the starting ID, including the start. |
| `Graaf.shortest_path(graph, start, target, selection: nil)` | Find a shortest path between two node IDs. The result is absent if no path exists. |
| `Graaf.dominates(graph, start, checkpoint, target, selection: nil)` | Check whether the target is reachable and every path from the start visits the checkpoint. |
| `Graaf.simple_paths(graph, start, target, max_edges, limit, selection: nil)` | List simple paths up to the requested length and count. Each path visits a node at most once. |
| `Graaf.back_edges(graph, root, selection: nil)` | List depth-first back edges by index. Visit the root first, then the remaining components. |
| `Graaf.cycle(graph, selection: nil)` | Return one directed cycle, or no path when the graph is acyclic. |
| `Graaf.topological_order(graph, selection: nil)` | Return every node in topological order or a cycle and the field where it closes. |
| `Graaf.strongly_connected_components(graph, selection: nil)` | Group nodes that can reach one another. Isolated nodes form their own groups. |
| `Graaf.prove(graph, claim, selection: nil)` | Return a policy decision with evidence or a counterexample. Arrival claims require the full graph. |

[Writing Graaf](https://github.com/bosun-ai/graaf-lang/blob/main/docs/format.md) · [Package guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md) · [MIT license](https://github.com/bosun-ai/graaf-lang/blob/main/LICENSE)
