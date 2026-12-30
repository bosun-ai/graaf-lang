# Derives and schema interop

For schemas shared as plain text between languages, see [A schema is a graph](schema-files.md). This guide covers Rust derives and JSON Schema export.

Graaf uses the Rust type that already owns a document's data. Add the graph attributes there. The text codec translates declarations into that type's Serde representation. Application logic sees the same payload types it uses elsewhere.

## Workspace

| Package | Responsibility |
| --- | --- |
| `graaf-lang` | Public entry point and derives, imported as `graaf`. Enable `petgraph` for the optional adapter. |
| `graaf-schema` | Static vocabulary and traits. It has no graph storage or parser. |
| `graaf-core` | Checked construction, topology, witnesses and indexed traversal. |
| `graaf-contracts` | Check required results across all arrivals and reconstruct a failing route. |
| `graaf-format` | Text reader, streaming formatter and source locations. |
| `graaf-edit` | Optional [source-preserving edits](editing.md) and rewrite previews. |
| `graaf-analysis` | Optional [traversals](analysis.md) and [policy checks](queries.md). |
| `graaf-diff` | Optional [graph differences](differences.md) and policy results across revisions. |
| `graaf-derive` | Procedural macros that read field roles and Serde names. |
| `graaf-schemars` | JSON Schema export with the graph contract. This is a separate dependency. |

The [binding guide](bindings.md) explains the optional `graaf-bindings` host registry and the four language features in the unpublished `graaf-packages` crate. [Benchmarks](benchmarks.md) live in the independent `graaf-benchmarks` package.

Use the [metro example](../examples/metro.rs) as a small standalone consumer. The [pipeline example](../tests/pipeline.rs) covers typed inputs and a flattened enum. The [relations tests](../tests/relations.rs) show a custom edge rule and the petgraph adapter.

## Mapping Rust to text

Derive `Serialize` to print, `Deserialize` to read, or both for a round trip. Graph construction from values already in memory only needs graph traits. Derives use the `::graaf` crate path. If your application renames the dependency, expose that name at the crate root with `extern crate your_alias as graaf;`.

| Derive | Attributes | Meaning |
| --- | --- | --- |
| `GraphSchema` | `#[graaf(nodes)]`, `#[graaf(edges)]` | Identify ordered collections. Use `Vec<T>` or a type that exposes a slice and the same owned iteration item. |
| `GraphSchema` | `#[graaf(entry)]` | An optional role for one required ID on types that have an entry. It appears as `entry: id` in text. |
| `Field` | `#[graaf(ty)]`, `#[graaf(required)]`, `#[graaf(default)]` | Supply [short declarations](#ordinary-rust-fields) for maps containing this record. |
| `Fields` | Serde names on members | Expose maps through a flattened record. |
| `Node` | `#[graaf(id)]`, `#[graaf(kind)]` | The ID must implement `AsRef<str>` and serialize as a string. The kind field holds a `NodeKind` enum. |
| `Node` | `#[graaf(requires)]` | Use `Option<graaf::Requirements>` for [one or more facts](queries.md) or `Option<graaf::Requirement>` for a single fact. |
| `NodeKind` | Serde names on variants | A unit, newtype or record variant becomes the node's type in text. |
| `Edge` | `#[graaf(from)]`, `#[graaf(to)]` | Two distinct string-like endpoint fields. Extra fields appear in a record after the target. |
| `Edge` | `#[graaf(kind)]` | Name the field that holds an `EdgeKind` or `Option<EdgeKind>` enum. |
| `EdgeKind` | `#[graaf(from(File), to(Symbol))]` | Restrict either or both endpoint kinds. An omitted side accepts all node kinds. |
| `EdgeKind` | `#[graaf(default)]` | Use this unit variant for a plain arrow. At most one variant can be the default. |
| `EdgeKind` | `#[graaf(route)]`, `#[graaf(outcome)]` | Give the edge execution semantics. An unmarked variant describes a structural relationship. |

Use an externally tagged enum for node kinds. Its Rust variant supplies the uppercase spelling in text. For example, `#[serde(rename = "approval")] Review { needed: u8 }` appears as `Review { needed: 2 }` and decodes as `{"approval":{"needed":2}}`. A named kind field wraps this object. Applying `#[serde(flatten)]` to the kind field places the variant directly in the node's record. Unit variants need a named field because their representation is a string.

For a graph whose nodes are in a flattened inner record, annotate that outer field with `#[serde(flatten)] #[graaf(nodes(steps: StepDef))]`. The nested Rust member and its serialized key must both be `steps`. Use the direct field role for ordinary graphs. The outer attributes refer to the serialized keys of flattened data.

## Edge kinds

Give each relationship its own variant. The [code index](../examples/codebase/schema.rs) uses a named field on the existing edge struct.

```rust,ignore
#[derive(Serialize, Deserialize, graaf::Edge)]
struct Link {
    #[graaf(from)] from: String,
    #[graaf(to)] to: String,
    #[graaf(kind)] relation: Relation,
}

#[derive(Serialize, Deserialize, graaf::EdgeKind)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Relation {
    #[graaf(from(Directory), to(Directory, File))]
    Contains,
    #[graaf(from(File), to(Symbol))]
    Declares { line: u32 },
    #[graaf(from(File), to(Symbol))]
    #[serde(rename = "ref")]
    References(u32),
}
```

- A unit variant gives `src -contains-> file`. A record gives `file -declares { line: 12 }-> parse`. A newtype gives `file -references(23)-> parse`. For several arguments, use named fields. Tuple variants with multiple values are unsupported.
- The Rust variant supplies the snake_case spelling in Graaf. Serde controls the stored tag and payload field names. Here `-references(23)->` produces `"relation": {"ref": 23}`. The kind field must be named. Put shared metadata on the surrounding edge struct.
- Endpoint lists use Rust node variant names, independent of Serde renames. `to(Directory, File)` accepts either kind. The derived graph checks the names during constant evaluation. For generic graphs that occurs when the schema is instantiated. A bad connection fails during ID resolution, before a host’s `check_edge` function. These constraints apply equally to `Checked::new` and text input.
- `#[graaf(default)]` is independent of Rust’s `Default` trait and Serde defaults. For a required field, `->` decodes to the default variant and printing spells out its name. For `Option<T>` the reader leaves the field absent, normally `None`. Both use the same logical default and check its endpoint rules. An explicitly written default remains explicit. With no default, every typed arrow must be named, even on an optional field. Plain graphs without an edge kind field continue to use `->`.
- Only a unit variant can be the default. An application can choose a structural, route or outcome default. Use `#[graaf(outcome, default)]` for a default result. A typed outcome’s payload belongs to its edge. A requirement checks the result name, irrespective of the payload.

The [order example](../examples/order.rs) uses `#[graaf(outcome, from(Pending), to(Paid))] Pay` and `#[graaf(route, from(Paid), to(Shipped))] Ship`. Only `pending.pay` is a result. The [infrastructure example](../examples/infrastructure.rs) needs neither results nor an entry.

### Existing port schemas

`#[graaf(ports)]` and `#[derive(graaf::Ports)]` remain available for earlier schemas. They expose unit variants as outcomes unless marked `#[graaf(route_only)]`. Older optional fields follow their Serde defaults. For a new schema use `#[graaf(kind)]` with `EdgeKind`, mark outcomes and routes explicitly and choose a unit default to accept `->`. The formatter uses named arrows for both schemas.

Hosts with an existing free-form condition can keep a final `#[serde(untagged)] #[graaf(route)] Custom(String)` variant. It has no name in the arrow vocabulary. The enum must have a default so that a plain arrow can carry such a condition in a record, as in `a -> b { on: "{{ ready }}" }`. Only string conditions are supported here. A catch-all value could accept malformed payloads. The host decides whether it can model such conditions when checking a requirement.

## Ordinary Rust fields

A graph can carry any Serde data supported by the [value grammar](format.md#grammar). Declare `name: String`, `description: Option<String>`, or `labels: BTreeMap<String, String>` on the graph. Serde handles names, types, defaults and unknown fields. Only node and edge collections and the optional entry need graph roles.

Maps can also offer [short declarations](format.md#short-declarations). In the [calibration example](../examples/fields/schema.rs), `limits: BTreeMap<String, Limit>` has no Graaf annotation. Its value type describes how to read `burst: Frames = 5`.

```rust,ignore
#[derive(Serialize, Deserialize, graaf::Field)]
struct Limit {
    #[graaf(ty)]
    unit: Unit,
    #[graaf(required)]
    enforced: bool,
    #[graaf(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    ceiling: Option<u16>,
}
```

- `unit` receives the name `Frames`. A Rust enum restricts the vocabulary. A `String` accepts any identifier.
- `enforced` is true for a bare type and false with `?` or `=`.
- `ceiling` receives the default. Here Serde rejects negative numbers and values above 65535. Omit an absent default on output to distinguish it from an explicit `null`.
- Other members use `with { ... }`. The three roles must be distinct, named, readable and writable. Their serialized keys and aliases cannot also appear inside `with`.

`GraphSchema` discovers `HashMap` and `BTreeMap` fields through their Rust types, including type aliases. For a generic value type, give it a `T: graaf::Field` bound where the graph is defined. Discovery happens at compile time. Plain maps retain the ordinary record syntax even when their data happens to have the same keys.

For an existing `#[serde(flatten)]` record, derive `graaf::Fields` on the inner struct to expose its maps. Each flattened record that contributes maps needs this derive. Serde renames and aliases work on both the map and its members. Completions, diagnostics and edits use the map's serialized name. With `#[serde(rename(serialize = "settings", deserialize = "controls"))]`, Graaf accepts `controls` and its own output `settings`, passes the map to Serde as `controls` and prints `settings`. Both names select the same map, so using both in one document is a duplicate. [The field tests](../tests/fields.rs) cover two maps with independent vocabularies, literal keys, aliases and source edits.

Run `cargo run --example fields` to format the example and `cargo run --example fields -- --schema` to inspect it. `x-graaf.fields.limits` contains `{"type":"unit","required":"enforced","default":"ceiling"}`. Schemars describes the underlying values. Rust code can resolve a field name with `schema.fields.resolve("limits")`.

## Host options

```rust,ignore
#[derive(Serialize, Deserialize, graaf::GraphSchema)]
#[graaf(name = "Pipeline", require(reachable, acyclic, unique_edges))]
#[graaf(header(title, params), footer(layout))]
struct Build {
    // graph fields and ordinary data
}
```

- `name` overrides the Rust type name in the document header.
- `require(reachable)` needs an entry. `acyclic` checks all components. `unique_edges` applies to ordered pairs even when edge kinds differ. Omit it for parallel routes.
- `edge_key = path` [distinguishes parallel edges](#distinguishing-parallel-edges) by a host key plus their ordered endpoints. Choose this or `unique_edges`.
- `header` and `footer` choose field order. Other data fields sort by name between the header and the entry. These options use serialized keys, including keys of flattened fields.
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

The default assumes that a named result on an edge describes what actually happened. Override this with `#[graaf(outcomes = task_outcomes)]` on the graph when the host can choose a route for other reasons. The callback has signature `fn task_outcomes(graph: &Task) -> Result<Vec<graaf::Outcomes>, graaf::Violation>`. It runs once when a requirement is present and once per independent arrival query. Return one entry per physical edge in declaration order.

| Outcome | Meaning |
| --- | --- |
| `One("pass")` | Only a passing result can follow the edge. |
| `AnyOf(&["pass", "fail"])` | Either outcome can select the same edge. |
| `AnyOf(&[])` | This edge cannot be selected in this model. |
| `Unknown` | The route is possible and the producer's latest result becomes unknown. |

Use only declared outcome names compatible with the source. Supply `AnyOf(&[])` for structural relationships. A missing set or a typo in a result name is an error. For unsupported control flow, return a `Violation` such as `Violation::at("links[3].on", "cannot determine the outcome of this condition")`. See [the full semantics](contracts.md) and [host callback tests](../tests/requirements.rs).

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
cargo add graaf-schemars --git https://github.com/bosun-ai/graaf-lang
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

The extension keeps the keys `port` for the serialized edge kind field and `ports` for its vocabulary. Each entry describes the text name, Serde tag, role (`relation`, `route` or `outcome`), payload shape (`unit`, `newtype` or `record`) and `from` and `to` lists. An empty list means unrestricted. `kind_required` tells an editor whether a plain arrow is legal. The ordinary JSON Schema describes the types of payload fields.

The extension exposes `header` and `footer` for order. The `fields` object maps compact declarations to Serde keys. It is empty when every data field uses ordinary Serde syntax. A schema with requirements supplies the field name in `requires`. Optional entries include `default_port`, `route_only` on individual variants and `rules.outcome_rule` for a host callback. The interop crate enables the Schemars implementation for `Requirement`. A null `action` denotes a flattened kind. A null `entry` or `port` means that role is absent. A custom edge rule appears by name only. The text contains no executable callbacks and the schema cannot transmit their implementation.

Ordinary JSON Schema tools consume the data schema. A Graaf-aware editor uses `x-graaf` to connect node names to variant fields, offer routes and label errors. JSON Schema alone cannot establish reachability or evaluate the host's code. A reader must still construct `Checked<G>`. For graph-only consumers `graaf::schema_for!(G)` returns the static contract directly.

## Graph libraries and revisions

Enable the optional adapter with `cargo add graaf-lang --git https://github.com/bosun-ai/graaf-lang --features petgraph`. `checked.to_petgraph()` builds a directed graph borrowing node and edge payloads. Its node indices match declaration positions. It retains parallel edges, self-loops and isolated nodes. Use `checked.outgoing(i)` when the sequence of transitions matters. It returns an empty iterator for an unknown index.

Treat only external IDs as stable across edits. A proof and all positions refer to a particular document order. Recheck a changed document and regenerate its witnesses. For a breaking schema change, select a new header or schema version in the application and keep the old reader while migrating existing files.

## Current limits

The codec reads graph records through Serde and materializes ordinary fields as JSON-compatible values. It cannot represent every Serde data model, borrowed payloads, non-string map keys with arbitrary structure, non-finite numbers or tagged YAML values faithfully. Use supported numeric ranges and finite floats. A custom Serializer and Deserializer must agree on graph names, roles and payload shape. Skipped node variants are outside the vocabulary. Typed edge variants must allow both reading and writing. The derives handle the supported graph roles, while custom representations may need manual trait implementations. The Schemars adapter expects an object-shaped root schema.

## Distinguishing parallel edges

By default Graaf keeps every occurrence. A graph may opt into `require(unique_edges)` to allow a single edge per ordered pair, or use `#[graaf(edge_key = service)]` to distinguish services between the same stops.

```rust,ignore
fn service(edge: &Link) -> (&'static str, &str) {
    match &edge.via {
        Some(Mode::Ride { line, .. }) => ("rail", line),
        Some(Mode::Ferry) => ("ferry", ""),
        Some(Mode::Walk) | None => ("walk", ""),
    }
}
```

The graph supplies the ordered endpoints. The callback returns the remaining part of the key and may borrow from the connection. It must be deterministic and obey Rust's `Eq` and `Hash` contracts. Here two train lines can serve the same stops. Changing a duration does not create another service. An implicit walk and a named walk have the same key. The [transit tests](../tests/edge_identity.rs) exercise these cases.

A host can translate duplicate, missing and unreachable node errors via `Violation::node_issue()`. It returns the role and ID so that the host needs no second lookup table or message parsing.

On a conflict `Violation::conflict()` gives the first field path. For a text read, `Error::conflict()` also gives its byte range. The regular path and span point to the second occurrence. The optional lookup table is discarded once the graph is checked.

## Editor data

`G::SCHEMA.suggest_edges(Some("Station"), Some("Pier"))` returns the compatible arrow kinds in declaration order. Pass `None` for an unknown end. The parser uses the same filter while completing an arrow. A host rule can still reject the payload or combination.

Rust doc comments supply kind descriptions. Each kind describes its payload as `unit`, `record` or `newtype`. A renamed Serde field retains the short language name. `aliases` lists additional accepted node spellings in the underlying data format. `allows_custom` marks an untagged string route.

The Schemars extension adds `payload_schema.$ref` where the generated schema exposes a named payload. Follow that local reference for its properties, defaults, examples and nested types. References work through flattened fields, local definitions and alternatives. A custom schema that hides the payload can omit the reference. The graph extension describes rule names, while the implementation stays with the host.
