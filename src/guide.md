In Rust, your types define which nodes and edges are allowed. Graaf resolves
references and checks your rules before returning a [`Checked`] graph.
Reading a graph never runs its nodes.

You can also [describe your graph in Graaf](https://github.com/bosun-ai/graaf-lang/blob/main/docs/schema-files.md).
Use [`Schema::load`] and [`Schema::parse`] with the default features
to check documents against the same schema in all five languages.

# Read a graph

Import the `graaf-lang` package as `graaf`. The
[installation guide](https://github.com/bosun-ai/graaf-lang#install)
shows how to add Graaf and Serde.

Mark the node and edge collections, then identify the fields that hold
IDs and kinds. Serde handles the other data, such as `minutes`.

```rust
use graaf::{Edge, GraphSchema, Node, NodeKind};
use serde::Deserialize;

#[derive(GraphSchema, Deserialize)]
#[graaf(require(reachable))]
struct Metro {
    #[graaf(entry)] start: String,
    #[graaf(nodes)] stops: Vec<Stop>,
    #[graaf(edges)] routes: Vec<Route>,
}

#[derive(Node, Deserialize)]
struct Stop {
    #[graaf(id)] id: String,
    #[graaf(kind)] kind: Place,
}

#[derive(NodeKind, Deserialize)]
enum Place { Station, Interchange }

#[derive(Edge, Deserialize)]
struct Route {
    #[graaf(from)] from: String,
    #[graaf(to)] to: String,
    minutes: u16,
}

let source = "Metro {
    entry: central
    central: Interchange
    lake: Station
    central -> lake { minutes: 4 }
}";
let metro = graaf::from_str_at::<Metro>("metro.graaf", source)?;
let (target, route) = metro.outgoing(0).next().unwrap();
assert_eq!(metro.graph().stops[target].id, "lake");
assert_eq!(route.minutes, 4);
# Ok::<(), graaf::Error>(())
```

Remove the arrow and `require(reachable)` rejects the isolated station.
Change `minutes` to `-1` and the error points to the incompatible value.

# Choose an operation

| Goal | Start here |
| --- | --- |
| Read text, a named buffer or a file | [`from_str`], [`from_str_at`], [`from_file`] |
| Check an existing Rust value | [`Checked::new`] |
| Visit edges in declaration order | [`Checked::outgoing`], [`Checked::links_from`] |
| Verify that a node reaches every other node | [`Checked::reachability_from`], [`Reachability::verify`] |
| Write to a string or a stream | [`to_string`], [`to_writer`] |
| Highlight an error or look up a field | [`Error::span`], [`from_str_with_spans`], [`Segment`] |
| Offer editor completions | [`expected`], [`SchemaInfo::suggest_edges`], [`Schema::suggest_edges`] |
| Inspect the contract without a graph | [`schema_for!`] |

# Define a schema

* Derive [`GraphSchema`](derive@GraphSchema), [`Node`](derive@Node) and
  [`Edge`](derive@Edge) on the records. The corresponding traits let
  generic code borrow [nodes](GraphSchema::nodes) and [edges](GraphSchema::edges).
* Use [`NodeKind`](derive@NodeKind) for node variants and [`EdgeKind`](derive@EdgeKind)
  for named arrows. [`EdgeRole`] distinguishes structural relations,
  routes and outcomes. Only an outcome can satisfy a [`Requirement`].
* Use [`Field`](derive@Field) for compact declarations in a map and
  [`Fields`](derive@Fields) when flattening a record that contains such maps.

# Optional features

Enable these features on `graaf-lang`. If an example uses a companion
crate directly, you can import the same items from `graaf`. For example,
`graaf_edit::Document` is available as `graaf::Document` with `edit`, and
`graaf_diff::compare` as `graaf::diff::compare` with `diff`.

| Feature | Use it to |
| --- | --- |
| `edit` | [Change a document](https://github.com/bosun-ai/graaf-lang/blob/main/docs/editing.md) while preserving unrelated text with `Document::edit`. |
| `analysis` | [Explore paths and cycles](https://github.com/bosun-ai/graaf-lang/blob/main/docs/analysis.md) with `Analyze::analysis`. |
| `proofs` | [Check a policy](https://github.com/bosun-ai/graaf-lang/blob/main/docs/queries.md) with `Analysis::prove` and inspect the evidence. |
| `diff` | [Compare two revisions](https://github.com/bosun-ai/graaf-lang/blob/main/docs/differences.md) with `diff::compare`. |
| `petgraph` | Borrow the node and edge data in a `DiGraph` with `Checked::to_petgraph`. |

For the full syntax and Serde attributes, see the
[language guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/format.md)
and [schema guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/schema.md).
