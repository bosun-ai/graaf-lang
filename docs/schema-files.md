# A schema is a graph

A code index can tell you which file declares a symbol. If an agent reverses that arrow, a perfectly readable index tells you that the symbol declares the file. Put the allowed directions and data types in a small graph of their own. Every reader can then catch the mistake.

## Describe the graph

Save this as [codebase.schema.graaf](../examples/schema/codebase.schema.graaf). Its nodes describe **kinds**. Each arrow describes one allowed pair of kinds and gives their relationship a name.

```graaf
Schema {
    name: "Codebase"
    rules: { acyclic: true }

    File: Node("String")
    Symbol: Node("String")

    File -edge("imports")-> File
    File -edge("declares")-> Symbol { fields: { line: "u32" } }
}
```

Save one instance as [example.graaf](../examples/schema/example.graaf).

```graaf
Codebase {
    lib: File("lib.rs")
    util: File("util.rs")
    parse: Symbol("parse")

    lib -imports-> util -declares { line: 42 }-> parse
}
```

Read the chain from left to right. The file `lib` imports the file `util`. The file `util` declares the symbol `parse` at line 42.

The loop from `File` to `File` in the schema is intentional. It lets one file import another. The rule `acyclic` applies to the **instances**. Add `util -imports-> lib` to the second file and the reader points to the closing `lib`.

## Read both files

The examples below print `declares`. Try changing `42` to `-1`. Every reader reports `example.graaf`, the path `edges[1].relation.declares.line` and the byte range of `-1`. Change `"u32"` to `"i32"` in the schema and reload it. The same program now accepts the number.

Use a build from this checkout for these examples. See [building the packages](bindings.md). Rust includes `Schema` by default. Try `cargo run --example schema` in the repository. Run each program in the directory containing the two files.

### Rust

```rust,no_run
use graaf::Schema;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schema = Schema::load("codebase.schema.graaf")?;
    let source = std::fs::read_to_string("example.graaf")?;
    let graph = schema.parse("example.graaf", &source)?;
    println!("{}", graph.edges()[1].kind);
    Ok(())
}
```

### TypeScript

```ts
import { readFile } from "node:fs/promises";
import { Schema } from "@bosun-ai/graaf-lang";

const schema = await Schema.load("codebase.schema.graaf");
const source = await readFile("example.graaf", "utf8");
const graph = schema.parse("example.graaf", source);
console.log(graph.edges[1].kind);
```

In a browser, pass a `File` to `Schema.load` after [initializing the reader](bindings.md#typescript). For text already in memory, use `Schema.fromStrAt(filename, text)`.

### Python

```python
from pathlib import Path
import graaf_lang as graaf

schema = graaf.Schema.load("codebase.schema.graaf")
source = Path("example.graaf").read_text(encoding="utf-8")
graph = schema.parse("example.graaf", source)
print(graph["edges"][1]["kind"])
```

### Ruby

```ruby
require "graaf"

schema = Graaf::Schema.load("codebase.schema.graaf")
source = File.read("example.graaf", encoding: "UTF-8")
graph = schema.parse("example.graaf", source)
puts graph["edges"][1]["kind"]
```

### Go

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

## Write a schema

`Schema` is an ordinary [derived Graaf graph](../crates/graaf-schema/src/definition.rs). Its fixed vocabulary lets Graaf read a schema using the same parser as the graph it describes. Loading a schema runs no project code. You can load many schemas, even with the same graph name, and choose one for each read.

| In the schema | In the document |
| --- | --- |
| `name: "Map"` | `Map { ... }` |
| `Town: Unit` | `a: Town` |
| `Town: Node("String")` | `a: Town("Utrecht")` |
| `Town: Record { name: "String", stops: "u16" }` | `a: Town { name: "Delft", stops: 2 }` |
| `Town: Record { name: "String", stops: "u16" } with { positional: "name" }` | `a: Town("Delft") { stops: 2 }` |
| `Town -edge("road")-> Town` | `a -road-> b` |
| `Town -edge("road")-> Town { value: "u16" }` | `a -road(34)-> b` |
| `Town -edge("road")-> Town { fields: { km: "u16" } }` | `a -road { km: 34 }-> b` |

These rows show alternatives. Give each kind one definition and start its name with an uppercase letter. Every field in a record is required. Extra fields are errors. An arrow takes either a single value or a set of named fields. Omit both for a bare arrow. Each hop in a chain needs its own name.

### Put one field in parentheses

Choose a field whose meaning is easy to guess. In the [library schema](../bindings/fixtures/library.schema.graaf), the book title reads well before the year.

```graaf
Schema {
    name: "Shelf"
    Book: Record { title: "String", year: "u32" } with { positional: "title" }
}
```

```graaf
Shelf {
    earthsea: Book("A Wizard of Earthsea") { year: 1968 }
}
```

The longer spelling `Book { title: "A Wizard of Earthsea", year: 1968 }` supplies exactly the same data. The writer uses the shorter one. The argument keeps its field type, name and source location. Supply it once. Omitting it or supplying both spellings is an error.

The schema checks the name as soon as it loads. It must refer to an existing field of a `Record`. In JSON, put `"positional": "title"` beside the kind's `name` and `definition`. A payload can itself contain a field called `positional`. See [the Rust equivalent](format.md#one-positional-field).

### Choose data types and relationships

Use `String`, `bool`, `u8`, `u16`, `u32`, `u64`, `i8`, `i16`, `i32`, `i64` or `f64`. Integer types check the range and reject fractions and quoted numbers. Formatting a finite `f64` may change its spelling. Reading the result preserves its value.

TypeScript's `parse`, `parseWithSpans` and `Document.parse` return JavaScript numbers. If an integer falls outside the safe range, the error points to its field and UTF-8 byte range. For example, `9007199254740993` fits in a `u64` but loses precision as a JavaScript number. Use `schema.format(path, source)` to keep that integer in text, or declare large identifiers as `String`.

You can repeat an arrow name with the **same payload** on different pairs. The [library schema](../bindings/fixtures/library.schema.graaf) allows `Author -owns-> Book` and `Publisher -owns-> Edition`. It rejects `Author -owns-> Edition`. A duplicate of the same declaration reports both locations.

### Select graph rules

Every read checks IDs, endpoint references, arrow directions and data. A document may also name an `entry` node. Choose any combination of the following rules in the schema. Each defaults to `false`.

| Rule | What the reader checks |
| --- | --- |
| `reachable` | There is an entry and every node can be reached from it by following arrows. |
| `acyclic` | No path of one or more arrows leads back to its start. |
| `unique_edges` | A directed pair appears at most once, even with different arrow names. |

For a graph that needs all three, write `rules: { reachable: true, acyclic: true, unique_edges: true }` next to `name`. Always name the flags. Both Graaf and JSON reject positional lists such as `rules: [true]`.

## Inspect and format a graph

Rust borrows IDs from the document and kind names from the schema. Keep both alive while you use the graph. Use `graph.outgoing(i)` to visit the links of node position `i`. Each link carries the target node and the original edge position. The other packages return a snapshot with `nodes`, `edges` and `outgoing`, indexed from zero. A payload is a scalar, an object or null. Go preserves the payload bytes in `json.RawMessage`.

- `schema.parse_with_spans` keeps half-open UTF-8 byte ranges for field paths. In the example, `nodes[0].kind` covers `File` and `nodes[0].kind.File` covers `"lib.rs"`. Slice the original bytes, especially when earlier text includes non-ASCII characters.
- `schema.suggest_edges(Some("File"), Some("Symbol"))` yields `declares` in Rust. Leave either end open to see every matching name. A name appears once even if it applies to several pairs.
- `schema.expected(prefix)` suggests what can follow unfinished text. It uses the actual source kind to filter arrow names and target IDs.
- `schema.format(path, source)` checks the graph and writes it with consistent spacing. It drops comments. `schema.to_string()` writes the schema itself. Use the spelling in your package's API reference.

In TypeScript, Python and Ruby, `Document.parse` also accepts a project schema. Its read-only `SchemaDocument` keeps the original text, graph and ranges. Its checked value is a data snapshot. Use a built-in or registered graph for analysis, editing and comparisons. In TypeScript, the following code uses the same `schema` and `source` as above.

```ts
import { Document } from "@bosun-ai/graaf-lang";

const doc = Document.parse("example.graaf", source, { schema });
const span = doc.locations()["edges[1].relation.declares.line"];
```

## Inspect the schema as a graph

The Rust type `graaf::SchemaDefinition` implements `GraphSchema`. For example, count the relationships that may leave `File` in the schema above.

```rust
let types = graaf::from_str_at::<graaf::SchemaDefinition>("codebase.schema.graaf", &text)?;
assert_eq!(types.outgoing(0).count(), 2);
let schema = graaf::Schema::try_from(types.into_inner())?;
```

The first read checks graph structure. The conversion checks the vocabulary, including conflicting declarations. `Schema::load` and `Schema::from_str_at` do both and keep source ranges. To change one rule in Rust, clone `schema.definition()` and pass the revised value to `Schema::try_from`.

The `graaf-schema` crate owns the definition, rules and allowed pairs. If you already have a `SchemaDefinition`, `graaf_schema::CompiledSchema::try_from(definition)` checks and indexes it without a text reader. `graaf::Schema::from(compiled)` reuses those indexes. Use `graaf::schema_for!(MyGraph)` for the `SchemaInfo` of an existing Rust type.

With `schemars` enabled on `graaf-schema`, a Rust editor host can call `graaf_schemars::schema_for::<graaf::SchemaDefinition>()`. Its `x-graaf` information describes the schema document itself. The [export test](../bindings/src/catalog/schema_files.rs) checks the node collection, arrow spelling and available scalar types.

## Exchange definitions as data

A Graaf schema can travel as a typed value or a JSON document. Use objects with named fields for the definition, its rules and each row in the `kinds` and `relations` arrays. The following definition describes a town and a road.

```json
{
  "name": "Map",
  "kinds": [{ "name": "Town", "definition": "Unit" }],
  "relations": [{ "from": "Town", "to": "Town", "definition": { "edge": "road" } }]
}
```

Use `serde_json::to_string(&schema)` in Rust. Python, Ruby and TypeScript expose a copy through `definition`, and Go uses `Definition()`. You can edit the copy and submit it as a new definition. Rust checks references and rules again. A scalar kind uses `{"Node":"String"}`. A record uses `{"Record":{"name":"String"}}`. On a relation, place `value` or `fields` alongside `definition`.

| Package | Read a JSON string or definition |
| --- | --- |
| Rust | `Schema::from_json_at(path, text)` or Serde's `Deserialize` |
| Python | `graaf.Schema.from_json_at(path, value)` |
| TypeScript | `Schema.fromJsonAt(path, value)` |
| Ruby | `Graaf::Schema.from_json_at(path, value)` |
| Go | `engine.Schema().FromJSONAt(ctx, path, text)` or `FromDefinition(ctx, path, value)` |

The data here describes a Graaf type graph. A [JSON Schema export](schema.md#editor-data) from Schemars describes a Serde representation for other tools. It cannot transport custom Rust checks. The Graaf reader rejects unrelated JSON Schema documents.

## Choose where rules live

Use a project schema for structural graphs with the kinds, fields and rules described above. Keep the approved schema under the application's control when the rules are mandatory. The caller chooses it. Loading a project schema leaves the registered graphs and their checks intact.

Use [Rust derives](schema.md) and [host registration](bindings.md#bring-a-rust-schema) for custom deserializers, application metadata, outcomes, `requires`, policy queries or source edits. A project schema cannot install callbacks or replace a registered type. Rust keeps indexes on the loaded schema. The foreign packages pass its definition to Rust on each request so separate engines and documents can share the format without a global registry.
