# Schema mistakes caught during compilation

<details>
<summary>Show examples of invalid derives and why they fail</summary>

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

The older `Ports` derive permits at most one default result. A routing label cannot serve as that default.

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

A relationship must reference node kinds declared by its graph.

```compile_fail,E0080
#[derive(graaf::GraphSchema)]
struct Code {
    #[graaf(nodes)] nodes: Vec<Entity>,
    #[graaf(edges)] edges: Vec<Link>,
}
#[derive(graaf::Node)]
struct Entity { #[graaf(id)] id: String, #[graaf(kind)] kind: Item }
#[derive(graaf::NodeKind)]
enum Item { File, Symbol }
#[derive(graaf::Edge)]
struct Link {
    #[graaf(from)] from: String, #[graaf(to)] to: String,
    #[graaf(kind)] relation: Relation,
}
#[derive(graaf::EdgeKind)]
enum Relation { #[graaf(from(Fiel), to(Symbol))] Declares }
```

A default must have enough information to construct the edge from a plain arrow.

```compile_fail
#[derive(graaf::EdgeKind)]
enum Connection { #[graaf(default)] Train(u32) }
```

A named edge has exactly one role.

```compile_fail
#[derive(graaf::EdgeKind)]
enum Role { #[graaf(outcome, route)] Paid }
```

A stored tag cannot also name a different relationship on input.

```compile_fail
#[derive(graaf::EdgeKind)]
enum Conflicting {
    #[serde(alias = "Calls")] References,
    Calls,
}
```

An untagged route may only catch string conditions. A catch-all value could
silently accept a malformed record as a custom route.

```compile_fail
#[derive(graaf::EdgeKind)]
enum Permissive {
    #[graaf(outcome, default)] Passed,
    Declares { line: u32 },
    #[serde(untagged)] #[graaf(route)] Custom(serde_json::Value),
}
```

An untagged route needs a default so that the reader accepts a plain arrow.

```compile_fail
#[derive(graaf::EdgeKind)]
enum NoDefault {
    #[graaf(outcome)] Passed,
    #[serde(untagged)] #[graaf(route)] Custom(String),
}
```

Compact declarations need a type, a required flag and a default slot.

```compile_fail
#[derive(graaf::Field)]
struct MissingDefault {
    #[graaf(ty)] unit: String,
    #[graaf(required)] enforced: bool,
}
```

The flag has to be a boolean.

```compile_fail
#[derive(graaf::Field)]
struct WrongFlag {
    #[graaf(ty)] unit: String,
    #[graaf(required)] enforced: String,
    #[graaf(default)] ceiling: Option<u16>,
}
```

A role cannot be hidden on input or output.

```compile_fail
#[derive(graaf::Field)]
struct HiddenDefault {
    #[graaf(ty)] unit: String,
    #[graaf(required)] enforced: bool,
    #[graaf(default)] #[serde(skip)] ceiling: Option<u16>,
}
```

A declaration and its metadata need distinct names, including Serde aliases.

```compile_fail
#[derive(graaf::Field)]
struct AmbiguousKey {
    #[graaf(ty)] unit: String,
    #[graaf(required)] enforced: bool,
    #[graaf(default)] #[serde(alias = "limit")] ceiling: Option<u16>,
    limit: String,
}
```

A type may define each role only once.

```compile_fail
#[derive(graaf::Field)]
struct TwoTypes {
    #[graaf(ty)] unit: String,
    #[graaf(ty)] kind: String,
    #[graaf(required)] enforced: bool,
    #[graaf(default)] ceiling: Option<u16>,
}
```

</details>
