# Asking questions about structure

Enable `analysis` and import `graaf::Analyze`. Run `cargo run --features analysis --example analyze` to find two relationships between a directory and a function.

```rust
let view = checked.analysis();
let start = view.node("src")?;
let item = view.node("parse")?;
let route = view.shortest_path(start, item);
let dependencies = view.select(|link| matches!(link.relation, Relation::Contains));
```

A checked graph has one ordered list of outgoing links per vertex. A `NodeIndex` or `EdgeIndex` is a compact position in **one graph**. Resolve persistent IDs again after any edit. Use `checked.links_from(node)` to traverse without another index. `Link::node` is the neighbor and `Link::edge` selects the original payload, even when several edges share the same endpoints.

Ordinary topology includes every edge. `select` keeps every vertex and restricts all subsequent queries on that view to the selected relationships. Successive selections intersect. Selection does not reinterpret outcomes or scheduling.

| Query | Meaning | Extra cost |
| --- | --- | --- |
| `node` | Stable ID to position | A lazy hash table of V entries, then expected constant time |
| `successors` | Neighbors in edge order | Scan the original outgoing links |
| `predecessors` | Incoming neighbors in edge order | First call builds the ID index and a reverse index in O(V + E) time and space |
| `select` | Freeze one decision per edge | O(E) time and space |
| `reachable_from`, `shortest_path` | Breadth-first search, fewest edges with source order breaking ties | O(V + E) time, O(V) search space |
| `dominates` | Every path to a live target visits the checkpoint, including endpoints | Two searches |
| `simple_paths(s,t,max_edges,limit)` | Vertex-simple routes in depth-first order, counting parallel links separately | O(V) search space plus yielded paths. Time can be exponential even before a match |
| `cycle`, `topological_order`, `back_edges` | A closed walk, a forward order or edges to active ancestors | Iterative depth-first search, O(V + E) time and O(V) search space plus output |
| `strongly_connected_components` | Groups whose vertices can all reach one another | Two passes in O(V + E), including reverse index construction |

A source reaches itself with zero edges. A self-loop is a cycle. Dominance of a disconnected target is false. No entry declaration is required. Identifiers remain application data and an index from another graph is never a substitute for an ID.

[Proofs and independent cases](../proofs/README.md) cover the model and its limits.
