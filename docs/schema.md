# Derives and schema interop

Graaf uses the Rust type that already owns a document's data. Add the graph attributes there. The text codec translates declarations into that type's Serde representation. Application logic sees the same payload types it uses elsewhere.

## Workspace

| Package | Responsibility |
| --- | --- |
| `graaf-lang` | Public entry point and derives, imported as `graaf`. Enable `petgraph` for the optional adapter. |
| `graaf-schema` | Static vocabulary and traits. It has no graph storage or parser. |
| `graaf-core` | Checked construction, topology, witnesses and indexed traversal. |
| `graaf-contracts` | Check required results across all arrivals and reconstruct a failing route. |
| `graaf-format` | Text reader, printer and source locations. |
| `graaf-derive` | Procedural macros that read field roles and Serde names. |
| `graaf-schemars` | JSON Schema export with the graph contract. This is a separate dependency. |

The [binding guide](bindings.md) explains the optional `graaf-bindings` host registry and the three features in the unpublished `graaf-packages` crate. [Benchmarks](benchmarks.md) live in the independent `graaf-benchmarks` package.

Use the [metro example](../examples/metro.rs) as a small standalone consumer. The [pipeline example](../tests/pipeline.rs) covers parameter groups and a flattened enum. The [relations tests](../tests/relations.rs) show a custom edge rule and the petgraph adapter.

## Mapping Rust to text

Derive `Serialize` to print, `Deserialize` to read, or both for a round trip. Graph construction from values already in memory only needs graph traits. Derives use the `::graaf` crate path. If your application renames the dependency, expose that name at the crate root with `extern crate your_alias as graaf;`.

| Derive | Attributes | Meaning |
| --- | --- | --- |
| `GraphSchema` | `#[graaf(nodes)]`, `#[graaf(edges)]` | Identify ordered collections. Use `Vec<T>` or a type that exposes a slice and the same owned iteration item. |
| `GraphSchema` | `#[graaf(entry)]` | An optional role for one required ID on types that have an entry. It appears as `entry: id` in text. |
| `Node` | `#[graaf(id)]`, `#[graaf(kind)]` | The ID must implement `AsRef<str>` and serialize as a string. The kind field holds a `NodeKind` enum. |
| `Node` | `#[graaf(requires)]` | Map `requires node.port` to an `Option<graaf::Requirement>` field. |
| `NodeKind` | Serde names on variants | A unit, newtype or record variant becomes the node's type in text. |
| `Edge` | `#[graaf(from)]`, `#[graaf(to)]` | Two distinct string-like endpoint fields. Extra fields appear in a record after the target. |
| `Edge` | `#[graaf(ports)]` | A `Ports` or `Option<Ports>` field. A missing port follows the host's normal Serde defaults. |
| `Ports` | Serde names on variants | Unit variants give snake_case source ports. Data-carrying variants use a normal edge record. |
| `Ports` | `#[graaf(default)]` | Interpret a missing optional port as this result. At most one unit variant may be the default. |
| `Ports` | `#[graaf(route_only)]` | Allow a routing label such as `loop_limit` on arrows and exclude it from requirements. |

Use an externally tagged enum for node kinds. Its Rust variant supplies the uppercase spelling in text. For example, `#[serde(rename = "approval")] Review { needed: u8 }` appears as `Review { needed: 2 }` and decodes as `{"approval":{"needed":2}}`. A named kind field wraps this object. Applying `#[serde(flatten)]` to the kind field places the variant directly in the node's record. Unit variants need a named field because their representation is a string.

For a graph whose nodes are in a flattened inner record, annotate that outer field with `#[serde(flatten)] #[graaf(nodes(steps: StepDef))]`. The nested Rust member and its serialized key must both be `steps`. Use the direct field role for ordinary graphs. The outer attributes refer to the serialized keys of flattened data.

### Host options

```rust,ignore
#[derive(Serialize, Deserialize, graaf::GraphSchema)]
#[graaf(name = "Pipeline", require(reachable, acyclic, unique_edges))]
#[graaf(header(title, params), parameters(params), footer(layout))]
struct Build {
    // graph fields and ordinary data
}
```

- `name` overrides the Rust type name in the document header.
- `require(reachable)` needs an entry. `acyclic` checks all components. `unique_edges` applies to ordered pairs even when ports differ. Omit it for parallel routes.
- `header` and `footer` choose field order. Other data fields sort by name between the header and the entry. These options use serialized keys, including keys of flattened fields.
- `parameters` enables [typed parameter groups](format.md#typed-parameter-groups). Their keys `type`, `required` and `default` have fixed meanings. The type names are strings decoded by the host.
- `check_edge = path` calls a Rust function for each resolved edge. It receives the source, edge and destination by reference. Return `Err(graaf::Violation::at("$", message))` to reject the connection or supply a relative field name for a more precise path.

A graph can require that every shuttle starts at a metro stop, ends at a hub and has positive duration. This rule also applies to `Checked::new` when a caller constructs the graph without using the text format.

```rust,ignore
fn route(from: &Station, edge: &Route, to: &Station) -> Result<(), graaf::Violation> {
    match (&from.category, &to.category) {
        (Category::Metro, Category::Hub { .. }) if edge.minutes > 0 => Ok(()),
        (Category::Metro, Category::Hub { .. }) => Err(graaf::Violation::at("minutes", "shuttles need positive time")),
        _ => Err(graaf::Violation::at("$", "shuttles must link a metro stop to a hub")),
    }
}
```

Use a dedicated ID newtype to enforce domain restrictions during deserialization. Host types decide how unknown fields, aliases, defaults and required values work. Prefer `#[serde(deny_unknown_fields)]` on ordinary records when typos must fail. Flattened types may need a custom deserializer. Graaf rejects duplicate record keys, graph role conflicts and missing endpoints independently of that choice.

## Outcome rules

Add a field to the existing node type. Its Serde name can differ from the keyword.

```rust,ignore
#[graaf(requires)]
#[serde(default, rename = "needs", skip_serializing_if = "Option::is_none")]
requirement: Option<graaf::Requirement>,
```

The [release schema](../examples/release/schema.rs) spells the result `pass` in text even though the edge variant serializes as `"approved"`. Its node serializes the requirement as `"needs": "review.pass"`. Use `Requirement::new("review", "pass")` for typed edits. The constructor checks both identifiers and `Checked::new` resolves the reference. Either a borrowed or owned graph can be checked.

The default assumes that a named result on an edge describes what actually happened. Override this with `#[graaf(outcomes = task_outcomes)]` on the graph when the host can choose a route for other reasons. The callback has signature `fn task_outcomes(graph: &Task) -> Result<Vec<graaf::Outcomes>, graaf::Violation>`. It runs once when a requirement is present. Return one entry per physical edge in declaration order.

| Outcome | Meaning |
| --- | --- |
| `One("pass")` | Only a passing result can follow the edge. |
| `AnyOf(&["pass", "fail"])` | Either outcome can select the same edge. |
| `AnyOf(&[])` | This edge cannot be selected in this model. |
| `Unknown` | The route is possible and the producer's latest result becomes unknown. |

Use names from the port vocabulary. A missing set or a typo in a result name is an error. For unsupported control flow, return a `Violation` such as `Violation::at("links[3].on", "cannot determine the outcome of this condition")`. See [the full semantics](contracts.md) and [host callback tests](../tests/requirements.rs).

## Borrowing identifiers

Use `String` for an independent graph. When the input stays in memory, use `&str` on entry, node ID and endpoint fields to avoid allocating a string for every occurrence. The graph then borrows the document. These two forms use the same reader and graph checks.

```rust,ignore
#[derive(Deserialize, graaf::Edge)]
struct Line<'a> {
    #[graaf(from)]
    from: &'a str,
    #[graaf(to)]
    to: &'a str,
    minutes: u16,
}

// On the graph type, pass the borrow through the collection.
#[derive(Deserialize, graaf::GraphSchema)]
struct Network<'a> {
    #[graaf(entry)]
    start: &'a str,
    #[graaf(nodes)]
    #[serde(borrow)]
    stops: Vec<Stop<'a>>,
    #[graaf(edges)]
    #[serde(borrow)]
    lines: Vec<Line<'a>>,
}
```

The [complete test](../tests/borrowing.rs) also wraps a borrowed ID in a newtype. It checks that the returned slices point into the caller's string and that error ranges still match. Use owned types for other fields, including commands, labels and nested data. They may require escape processing, indentation removal or custom Serde decoding. Retaining an entire source buffer can cost more than copying a few short IDs.

## Schema interop

```sh
cargo add graaf-schemars --git ssh://git@github.com/bosun-ai/graaf-lang.git
cargo add schemars@1
cargo run --example metro -- --schema
```

Derive `schemars::JsonSchema` on the graph and its data types. `graaf_schemars::schema_for::<Metro>()` returns a native `schemars::Schema` for the serialized Rust data. Pass this directly to a schema consumer or serialize it with `serde_json::to_string_pretty`. Use `schema.as_value()` to inspect the following root extension without copying the schema. This excerpt omits some fields.

```json
{
  "x-graaf": {
    "name": "Metro",
    "entry": "start",
    "nodes": "stops",
    "edges": "routes",
    "id": "id",
    "action": "kind",
    "kinds": [
      { "name": "Station", "field": "Station", "unit": false },
      { "name": "Interchange", "field": "Interchange", "unit": true }
    ],
    "from": "from",
    "to": "to",
    "rules": {
      "reachable": true,
      "acyclic": false,
      "unique_edges": false,
      "edge_rule": null
    }
  }
}
```

The extension also exposes `port`, `ports`, `header`, `footer` and `parameters`. A schema with requirements supplies the field name in `requires`. Optional entries include `default_port`, `route_only` on individual variants and `rules.outcome_rule` for a host callback. The interop crate enables the Schemars implementation for `Requirement`. A null `action` denotes a flattened kind. A null `entry` or `port` means that role is absent. A custom edge rule appears by name only. The text contains no executable callbacks and the schema cannot transmit their implementation.

Ordinary JSON Schema tools consume the data schema. A Graaf-aware editor uses `x-graaf` to connect node names to variant fields, offer routes and label errors. JSON Schema alone cannot establish reachability or evaluate the host's code. A reader must still construct `Checked<G>`. For graph-only consumers `graaf::schema_for!(G)` returns the static contract directly.

## Graph libraries and revisions

Enable the optional adapter with `cargo add graaf-lang --git ssh://git@github.com/bosun-ai/graaf-lang.git --features petgraph`. `checked.to_petgraph()` builds a directed graph borrowing node and edge payloads. Its node indices match declaration positions. It retains parallel edges, self-loops and isolated nodes. Use `checked.outgoing(i)` when the sequence of transitions matters. It returns an empty iterator for an unknown index.

Treat only external IDs as stable across edits. A proof and all positions refer to a particular document order. Recheck a changed document and regenerate its witnesses. For a breaking schema change, select a new header or schema version in the application and keep the old reader while migrating existing files.

## Current limits

The codec reads graph records through Serde and materializes ordinary fields as JSON-compatible values. It cannot represent every Serde data model, borrowed payloads, non-string map keys with arbitrary structure, non-finite numbers or tagged YAML values faithfully. Use supported numeric ranges and finite floats. A custom Serializer and Deserializer must agree on graph names, roles and payload shape. Skipped variants are outside the vocabulary. The derives handle the supported graph roles, while custom representations may need manual trait implementations. The Schemars adapter expects an object-shaped root schema.
