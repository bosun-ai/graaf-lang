# Schema mistakes caught during compilation

Reachability needs a declared entry field.

```compile_fail
use graaf::GraphSchema;
#[derive(GraphSchema)]
#[graaf(require(reachable))]
struct MissingEntry {
    #[graaf(nodes)] nodes: Vec<Node>,
    #[graaf(edges)] edges: Vec<Edge>,
}
#[derive(graaf::Node)]
struct Node { #[graaf(id)] id: String, #[graaf(kind)] kind: Kind }
#[derive(graaf::NodeKind)]
enum Kind { Step }
#[derive(graaf::Edge)]
struct Edge { #[graaf(from)] from: String, #[graaf(to)] to: String }
```

Node variants have to retain a Serde tag so consumers can recover the kind.

```compile_fail
#[derive(graaf::NodeKind)]
#[serde(untagged)]
enum Ambiguous { Source(String), Destination(String) }
```

Two endpoint roles cannot refer to a single field.

```compile_fail
#[derive(graaf::Edge)]
struct BadLink { #[graaf(from, to)] id: String }
```

A graph schema cannot silently change names when reading a document back.

```compile_fail
#[derive(graaf::NodeKind)]
enum Asymmetric {
    #[serde(rename(serialize = "a", deserialize = "b"))]
    Start(String),
}
```

A schema can have at most one default result. A routing label cannot also
serve as that default.

```compile_fail
#[derive(graaf::Ports)]
enum Ambiguous {
    #[graaf(default)] Success,
    #[graaf(default)] Failure,
}
```

```compile_fail
#[derive(graaf::Ports)]
enum Invalid {
    #[graaf(route_only, default)] Limit,
}
```
