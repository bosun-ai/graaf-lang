# Graaf for Python, TypeScript, Go and Ruby

Use the same graph rules in an editor, a script and a service. Each package calls the Rust reader. It can also answer questions about paths, explain a failed policy, edit the original text and compare two revisions.

Start with a working example in [Python](../bindings/python/README.md), [TypeScript](../bindings/typescript/README.md), [Go](../bindings/go/README.md) or [Ruby](../bindings/ruby/README.md). Each one finds a route to `ship` that skips `review`, then shows what changes when that route is gone. Each README lists the operations using that language's names.

The packages include these guides for offline reading. Look in `graaf_lang/guides/` in Python, `dist/guides/` in npm and `guides/` in the Go module or Ruby gem. Links to the repository's tests and examples need a checkout.

## Load your own graph

[Write a schema in Graaf](schema-files.md) to define node kinds, arrow names, their fields and the connections you allow. The same file works in every package. You can also exchange the checked schema as a typed definition or JSON.

| Package | Load a file | Read a checked graph |
| --- | --- | --- |
| Python | `graaf.Schema.load(path)` | `schema.parse(file, text)` |
| TypeScript | `await graaf.Schema.load(path)` | `schema.parse(file, text)` |
| Go | `engine.Schema().Load(ctx, path)` | `schema.Parse(ctx, file, text)` |
| Ruby | `Graaf::Schema.load(path)` | `schema.parse(file, text)` |

Use `Schema` to load a file. Use `SchemaInfo` to inspect a registered graph. A project graph exposes checked rows, outgoing links, source locations, formatting and completion. Use a built-in or registered graph for the analysis, edit and comparison operations below.

## Compare project schemas

Pass two checked schemas and the same list of documents to Rust. Each entry
supplies `document` and `source`. The [worked example](differences.md#what-will-a-new-schema-break)
shows which files still load after an integer type changes.

| Package | Read a schema with locations | Compare both versions |
| --- | --- | --- |
| Python | `graaf.Schema.from_str_with_spans(file, text)` | `graaf.diff.compare_schemas(old, new, documents)` |
| TypeScript | `graaf.Schema.fromStrWithSpans(file, text)` | `graaf.diff.compareSchemas(old, next, documents)` |
| Go | `engine.Schema().FromStrWithSpans(ctx, file, text)` | `engine.Diff().CompareSchemas(ctx, old, next, documents)` |
| Ruby | `Graaf::Schema.from_str_with_spans(file, text)` | `Graaf::Diff.compare_schemas(old, proposed, documents)` |

The reader returns the schema and the map of UTF-8 byte ranges. Go returns
an error as its last result. The report lists `changes` to declarations and
one result for each entry in `documents`. A missing `before` or `after`
diagnostic means that read succeeded. In Go, the corresponding error pointer
is nil. Only the files supplied to this call were checked.

## The shipped graphs

```graaf
Dag {
    entry: review
    review: Node
    publish: Data("ship") requires review.pass with { label: "Publish" }
    explain: Data({ reason: "needs changes" })

    review -pass-> publish
    review -fail-> explain
}
```

Select the schema in the caller. The document header must match. This keeps a file from changing the host's policy.

| Schema | Entry | Cycles | Disconnected nodes | Repeated source and target |
| --- | --- | --- | --- | --- |
| `Multigraph` | Absent | Allowed | Allowed | Allowed |
| `Graph` (default) | Required | Allowed | Allowed | Allowed |
| `Dag` | Required | Rejected | Rejected | Rejected, even with different edge kinds |

`Graph` and `Dag` check unique IDs, the entry, endpoints and declared requirements. They use the same [Rust types](../bindings/src/catalog.rs).

- `Node` has no payload. `Data(value)` carries any supported [ordinary value](format.md#data), including a record, list or `null`.
- A plain arrow means `pass`. The two execution schemas define `-pass->` and `-fail->` as outcomes and `-fallback->` as a route without a known result. Only the first two can appear in `requires`. Read the [rules for every arrival](contracts.md).
- Put a record in the graph's `meta:` field. Nodes accept `with { label: "…", meta: { … } }`. Edge records take the same two optional fields directly after the target.
- The execution graph has `entry`, `nodes` and `edges` in declaration order. A node has `id`, `kind` and optional `requires` such as `review.pass` or `[a.pass, b.fail]`. A kind is `"Node"` or `{"Data": value}`. An edge has `from`, `to` and an optional `on` condition. An omitted `on` stays omitted. An empty metadata record is omitted when writing.

Get ordinary editable data with `checked.graph()`. The formatter checks that data again, drops comments and may join adjacent arrows into chains.

### Structural links

```graaf
Multigraph {
    app: Data({ file: "app.rs" })
    parse: Node with { label: "parse" }
    unused: Node

    app -link-> parse { label: "calls" meta: { line: 9 } }
    app -> parse { label: "calls" meta: { line: 14 } }
    parse -> parse
}
```

Select `Multigraph` in the caller to load [this code index](../bindings/fixtures/network.graaf). It permits isolated nodes, self-loops and repeated connections. A plain arrow and `-link->` both represent structural relationships. Use labels for the domain name and metadata for individual observations. The document omits an entry point and has no outcomes or requirements.

`Graph` and `Dag` accept `requires [a.pass, b.fail]` as well as a scalar. Python, TypeScript and Ruby expose a string or a nonempty list. Go uses one `Node.Requires` slice and writes a single fact as a scalar. A duplicate diagnostic includes the earlier position in `conflict` alongside the primary path and range.

## Start from the Rust API

A graph you can edit and a graph you can trust have different jobs. `from_str` returns a `Checked` value. Ask this value for an `analysis()` to run queries. Ask it for `graph()` to get a copy you can change. Use `Checked.new` to check that copy or `to_string` to check it and write fresh text.

When comments or exact positions matter, start with `Document.parse`. A document keeps the source, the checked graph and the locations together. `doc.edit()` collects changes. `edit.apply()` checks them together and returns a new document. The original stays available even if an edit fails.

See the [Rust example](../bindings/src/catalog/checkpoint.rs) and its counterparts in the four package READMEs. The public names follow the Rust module or type that owns each operation. Free functions in companion crates live under `format`, `schema` or `schemars`. The Rust `diff` module stays together.

| Rust | Python | TypeScript | Go | Ruby |
| --- | --- | --- | --- | --- |
| `graaf::from_str` | `graaf.from_str` | `graaf.fromStr` | `engine.FromStr` | `Graaf.from_str` |
| `Document::parse` | `graaf.Document.parse` | `graaf.Document.parse` | `engine.ParseDocument` | `Graaf::Document.parse` |
| `Analyze::analysis` | `checked.analysis()` | `checked.analysis()` | `checked.Analysis()` | `checked.analysis` |
| `Analysis::prove` | `view.prove` | `view.prove` | `view.Prove` | `view.prove` |
| `Document::edit` | `doc.edit()` | `doc.edit()` | `doc.Edit()` | `doc.edit` |
| `Edit::disconnect` | `edit.disconnect` | `edit.disconnect` | `edit.Disconnect` | `edit.disconnect` |
| `graaf::diff::compare` | `graaf.diff.compare` | `graaf.diff.compare` | `engine.Diff().Compare` | `Graaf::Diff.compare` |
| `graaf_format::node_text` | `graaf.format.node_text` | `graaf.format.nodeText` | `engine.Format().NodeText` | `Graaf::Format.node_text` |
| `graaf_schemars::schema_for` | `graaf.schemars.schema_for` | `graaf.schemars.schemaFor` | `engine.Schemars().SchemaFor` | `Graaf::Schemars.schema_for` |

Pass a schema when you read a document or check a plain record. A checked graph, analysis, document or edit already knows its schema and document name. In Go an engine owns the compiled reader. Pass a context to methods that run it.

### Trace one of two parallel arrows

```python
import graaf_lang as graaf

text = "Graph { entry: a a: Node b: Node a -> b a -fail-> b }"
doc = graaf.Document.parse("routes.graaf", text)
checked = doc.checked()
view = checked.analysis().select([1])
path = view.shortest_path("a", "b")
assert path is not None and path.edges == [1]
start, end = path.edge_spans(doc)[0]
assert b"-fail->" in doc.source().encode()[start:end]
```

There are three ways to refer to something in this graph.

- Use a **node ID** such as `"a"` in a query. `view.successors("a")` gives the neighboring IDs and original arrow positions.
- Use a **node position** to inspect the index. `view.node("a")` gives `0`. `checked.node_at(0)` gives `"a"`. `checked.links_from(0)` pairs target positions with arrow positions. `checked.outgoing(0)` pairs target positions with the actual edge records.
- Use an **arrow position** to distinguish the two arrows. `doc.edge(1)` gives an occurrence for the second one. It belongs to this document only. Get fresh occurrences after each edit.

All positions start at zero and follow declaration order. An [analysis](analysis.md) selection keeps every node and narrows the current set of arrows. The empty list keeps none. You can also filter with a predicate, a Ruby block or Go's `SelectFunc`. The paths you get back still refer to the full graph.

### Change the graph and check its policies

Continue with the document above.

```python
edit = doc.edit()
edit.disconnect(doc.edge(1))
fixed = edit.apply()
assert len(fixed.checked().analysis().successors("a")) == 1
assert len(doc.checked().graph()["edges"]) == 2

comparison = graaf.diff.compare(doc.checked(), fixed.checked())
assert not comparison.is_empty()
```

Each edit refers to the original source. Two edits that touch the same bytes can conflict. To rename `b` after disconnecting its arrow, start a new batch with `fixed.edit()`.

Use [edits](editing.md) to rename, insert or remove nodes, set a value, connect or disconnect nodes, replace one edge or insert a node between two others. `edit.set(["nodes", 0, "meta", "a.b"], value)` treats `"a.b"` as a single key. If you have an entire replacement graph, call `doc.preview(target)` and inspect the candidate text. A full rewrite can drop comments.

A [policy](queries.md) can return evidence, a counterexample, an unreachable target or an unsupported model. For example, checking every arrival needs the full graph. Selecting a subset could hide an arrival. For a structural graph, `checked.outcomes()` gives an empty list for each link. A route with an unknown outcome has a null entry instead.

Pass claims and explicit ID renames to [`diff.compare`](differences.md) to see how a change affects those policies. `diff.compare_by` matches nodes by a unique string at a JSON pointer such as `/meta/key`. Each policy result has a before and after decision. `changed()` reports whether their statuses differ.

## Python

With CPython 3.10+, install a release with `python -m pip install graaf-lang`. To build from source, install Rust, activate a virtual environment and run this from the repository root.

```sh
python -m pip install .
```

```python
import graaf_lang as graaf

checked = graaf.from_file("bindings/fixtures/publish.graaf", schema="Dag")
graph = checked.graph()
assert graph["nodes"][1]["requires"] == "review.pass"
text = graaf.to_string(graph, schema="Dag")
assert graaf.from_str(text, schema="Dag").graph() == graph
```

`from_file(path)` reads UTF-8 bytes, preserving CRLF offsets. `from_str(source, document="ship.graaf")` accepts memory input. Both accept the keyword `schema`. The PyO3 module releases the interpreter while Rust handles a request. The wheel includes typed dictionaries and `py.typed`. It uses `typing-extensions` for optional keys on Python 3.10+. `GraafError` is a `ValueError`.

For a local wheel and source archive, install Maturin 1.17.1 and run `maturin build --release --out dist` and `maturin sdist --out dist`. Install one into a clean environment and run `python -m unittest discover -s bindings/python/tests`.

The all-feature Rust tests link a Python interpreter. If a Python version manager selects an installation whose shared library has moved, use a virtual environment or set `PYO3_PYTHON` to an interpreter with a working shared library, for example `export PYO3_PYTHON="$(command -v python3)"` on macOS.

## TypeScript

The ESM package runs in Node 22+ and modern browsers. It includes WebAssembly and TypeScript declarations. The Node entry reads the adjacent module from disk. Browsers fetch it once using top-level await. Keep the emitted `.wasm` file next to the JavaScript or let your bundler handle its relative URL. Serve it as `application/wasm`.

```ts
import * as graaf from "@bosun-ai/graaf-lang";

const options = { schema: "Dag", document: "example.graaf" } as const;
const checked = graaf.fromStr("Dag { entry: a a: Node b: Node a -> b }", options);
console.log(checked.analysis().shortestPath("a", "b")?.nodes);
```

Use TypeScript 5.4+ with a literal `schema` for a precise return type. If you choose a schema at runtime, check `"entry" in graph` before using its entry. `checked.graph()` returns an editable copy.

Use `await graaf.fromFile(file, options)` with a browser `File`. The Node entry also accepts a path or file URL. `await graaf.toWriter(writer, graph, options)` accepts a writer with a `write(text)` method. Catch `GraafError` for document failures. JavaScript numbers cannot represent every Graaf integer. The adapter rejects non-finite numbers and integers outside the safe range. Store exact large identifiers as strings.

Build from the checkout with Node, npm, stable Rust and the **same version** of `wasm-bindgen-cli` as `wasm-bindgen` in the workspace lockfile. The following commands use jq.

```sh
rustup target add wasm32-unknown-unknown
version=$(cargo metadata --all-features --locked --format-version 1 | jq -r '.packages[] | select(.name == "wasm-bindgen").version')
cargo install wasm-bindgen-cli --version "=$version" --locked
cd bindings/typescript
npm ci --ignore-scripts
sh pack.sh
sh test-package.sh "$PWD"/dist/*.tgz
```

The packaging script sets the npm version from Cargo before it runs `npm pack`. Use `npm install /path/to/bindings/typescript/dist/bosun-ai-graaf-lang-*.tgz` in another project, substituting the archive you built. Install a release with `npm install @bosun-ai/graaf-lang`.

## Go

The module embeds the Rust reader compiled to WASI. Reuse an `Engine` to share compilation. Each call gets fresh memory, input and output, without filesystem or network access. Calls may run concurrently. Cancel the context to stop work.

```go
package main

import (
    "context"
    "fmt"
    "log"

    "github.com/bosun-ai/graaf-lang/bindings/go"
)

func main() {
    ctx := context.Background()
    engine, err := graaf.New(ctx)
    if err != nil { log.Fatal(err) }
    defer engine.Close(ctx)

    opts := graaf.Options{Schema: "Dag", Document: "example.graaf"}
    checked, err := engine.FromStr(ctx, "Dag { entry: a a: Node b: Node a -> b }", opts)
    if err != nil { log.Fatal(err) }
    fmt.Println(checked.Graph().Edges[0].To)
}
```

`engine.ToString(ctx, graph, opts)` returns checked text. Use `errors.As` with `*graaf.Error` for graph failures. For policy checks, use the generated `graaf.ClaimKindCheckpoint` and `graaf.VerdictStatusProven` constants. A zero `graaf.NodeKind` means `Node`. Set `Kind.Data` to a `json.RawMessage` for `Data(value)`. Metadata values also preserve their JSON bytes.

Use Go 1.25 or later. From a source checkout, `go generate` builds the embedded reader and links `codegen/_api.go` into the package so Go can compile methods alongside their receivers. Rerun it when Rust changes.

```sh
rustup target add wasm32-wasip1
cd bindings/go
go generate ./...
go test -race ./...
```

Point another local Go project at this directory with `go mod edit -replace github.com/bosun-ai/graaf-lang/bindings/go=/absolute/path/to/graaf-lang/bindings/go` and run `go mod tidy` after adding the import.

Install a release with `go get github.com/bosun-ai/graaf-lang/bindings/go@latest`. Each module tag includes the tested WASI binary, so consumers can use it without Rust or cgo. On `main`, use the local build above.

## Ruby

Use Ruby 3.3+ on a platform supported by the `wasmtime` gem. Install a release with `gem install graaf-lang` or build the gem from the repository root with Rust installed.

```sh
rustup target add wasm32-wasip1
sh bindings/build-wasi.sh ruby
cd bindings/ruby
gem build graaf-lang.gemspec --strict
gem install ./graaf-lang-*.gem
ruby example.rb
```

```ruby
require "graaf"

checked = Graaf.from_str("Dag { entry: a a: Node b: Node a -> b }", schema: "Dag")
puts checked.analysis.shortest_path("a", "b").nodes.join(" -> ")
```

`Graaf.from_file(path)` reads a local file. `checked.graph` returns a hash with string keys. The gem ships RBS signatures in `sig/`. Rescue `Graaf::Error` to inspect a failure. From `bindings/ruby`, run `sh test-package.sh ./graaf-lang-*.gem` to test an archive in a temporary gem directory with the locked dependencies. The suite runs with the RBS checker on real calls to the installed gem. The gem compiles the embedded WASI reader once and gives each call fresh memory and streams.

## Diagnostics and completion

| Operation | Python | TypeScript | Go | Ruby |
| --- | --- | --- | --- | --- |
| Enumerate compiled schemas | `schemas()` | `schemas()` | `engine.Schemas(ctx)` | `Graaf.schemas` |
| Read vocabulary and rules | `schema_for("Dag")` | `schemaFor("Dag")` | `engine.SchemaFor(ctx, "Dag")` | `Graaf.schema_for("Dag")` |
| Ask what goes at the cursor | `expected(prefix, schema="Dag")` | `expected(prefix, options)` | `engine.Expected(ctx, prefix, opts)` | `Graaf.expected(prefix, schema: "Dag")` |

For `Graph { a: Node b: Node a -fail-> b`, the hint is `{"kind":"edgeTarget","nodes":["a","b"]}`. These IDs match the endpoint rules for the last arrow. Filter them with the partial ID under the cursor.

For `Dag { entry: a a: Node b: Node requires a.` the hint is `outcome`. For `Dag { entry: a a: Node a -fa` the hint is `{"kind":"edgeKind","names":["pass","fail","fallback"]}`. Filter these names by the unfinished word in the editor. A restricted outcome hint also includes `names`. Other categories are `nodeKind`, `requirement`, `port` (older dot syntax) and `fieldType`. A `nodeKind` hint for `check: ` includes `"field":"check"` so a host can suggest values for a root field with that name. Explicit `node check: ` only asks for node kinds. A custom Rust map can return `{"kind":"fieldType","field":"limits"}`. The `schema.fields` object gives each map's declaration keys. A `requirement` hint includes the node IDs declared so far. A `key` hint includes `path` and `excluded` for field suggestions inside a record. A `value` hint includes the Serde `path` of the value. The absence of a hint is `None`, `null` or `nil`. See [completion semantics](format.md#completing-a-document).

The schema’s `ports` array gives the text and Serde names, `role`, `payload` and the allowed `from` and `to` node kinds. An empty list allows every kind. See [the Rust schema](schema.md#edge-kinds) for the shapes of the three payload forms.

Errors include the document name, a Serde field path such as `nodes[1].requires` and, when available, a source span and an ordered route of spans. A span gives the start and exclusive end in **UTF-8 bytes**. Slice `source.encode("utf-8")` in Python, `new TextEncoder().encode(source)` in JavaScript, `source.byteslice(start...stop)` in Ruby or the source string directly in Go. Python and Ruby file reads and Go source reads reject invalid UTF-8 and report the offending bytes in the original input. Errors on edited values can have no text location. Use `document` or `Document` to label memory input. The default is `<memory>`.

## Bring a Rust schema

The [Rust library](schema.md) supports domain types such as `Release` and `Metro`. The prebuilt packages support project schemas alongside the three compiled types above. A JSON Schema description cannot carry Rust deserializers, edge checks or outcome functions. To expose those rules in your application, register the actual Rust types with `graaf-bindings`.

```rust,ignore
use graaf_bindings::graphs;

let hosts = graphs![Release, Metro];
let response = hosts.call(r#"{"op":"schema","schema":"Release"}"#);
```

The graph needs `GraphSchema`. The graph, nodes and edges each need `Serialize` and `DeserializeOwned` so callers can edit individual records. The [host test](../bindings/tests/host.rs) registers the release, code index and calibration schemas. It tests result requirements, typed edge payloads, endpoint checks on edited data and filtered completion in the middle of a chain. Named requests always use the compiled types. Register each schema name once. All packages and custom registries accept schema files by default. Files cannot change the policies for registered names. If a custom host should only accept its own graph types, call `registry.registered_only()`.

A request has `op`, `schema` and an optional `document`. Text goes in `source`, a serialized graph in `graph`, and additional arguments in `args`. Only `schemas` omits the schema name. A reply is either `{"ok": …}` or `{"error": …}`. No operation executes a node.

```json
{
  "op": "shortest_path",
  "schema": "Graph",
  "graph": {
    "entry": "a",
    "nodes": [{"id": "a", "kind": "Node"}, {"id": "b", "kind": "Node"}],
    "edges": [{"from": "a", "to": "b"}]
  },
  "args": {"start": "a", "target": "b", "selection": [0]}
}
```

For JSON Schema export, enable the `schema` feature on `graaf-bindings`, derive `schemars::JsonSchema` on the graph and its records, and register `graphs![described; Release, Metro]`. With `generate` enabled, `Registry::contract()` describes the typed operations for those registrations. For a custom distribution, start with [the packaged registry](../bindings/src/catalog.rs). Adapt the generators and any language-specific encodings to your records, then regenerate, rebuild and test. The included generators target the three shipped schemas and the shared project schema API.

### What crosses the language boundary

Each package keeps a copy of the checked graph. `checked.node_at(i)` reads an ID from that copy. `doc.edge_spans([1, 0, 1])` reads byte ranges from the document’s own source map, in the requested order, including repeats. Neither lookup sends the graph or source back to Rust.

`edit.apply()` sends the original source and the whole batch to Rust once. Rust reads the original, checks the edited text and returns the new source, graph, locations and syntax ranges together. The package uses that result directly. Get fresh edge handles from the new document.

For a custom host, the `apply` operation returns `source` and `located`. The latter has the same shape as `parse_with_spans`. The `edit` operation still returns just the text.

Graph analysis sends JSON-compatible data to Rust, which checks the graph before answering. The [native measurements](benchmarks.md) exclude transfer and reconstruction. Use Rust for repeated traversals that need a shared in-memory index or for streaming large graphs. The package writers format the full text before writing it.

Node and edge indices travel as zero-based positions. Queries use IDs so callers can refer to nodes across revisions. Paths carry IDs and original arrow positions, and accept a document to locate those arrows. Use `graph()` to get an independent copy where Rust can borrow a graph or consume it with `into_inner`. Read record fields directly for IDs, endpoints and requirements.

The low-level `graaf_contracts` calls take Rust ID and adjacency callbacks. Reading a checked graph runs those requirement checks. Use an arrival claim on `analysis()` to query an individual fact.

Rust owns the derives, custom rule and identity callbacks, diagnostic constructors, host registration and the `petgraph` adapter. Application code can still call the rules compiled into its reader. A caller cannot send executable code in a graph.

## Regenerate the packages

Each `codegen/` directory contains generated source or signatures. Change the Rust definitions or [generators](../scripts/bindings/) and commit the new output alongside them. Keep handwritten code outside these directories. The generated examples and API tables stay in each package’s README so readers see them on the package page.

Run these commands at the repository root. Generation uses stable Rust, Python 3.11+ with pip 25.1+, Node 22+, npm and `gofmt`. Use a virtual environment. The packages ship their generated files, so installing a package never runs the type generators.

```sh
python -m pip install --group generate
npm ci --ignore-scripts --prefix bindings/typescript
python scripts/bindings/generate.py
python scripts/bindings/generate.py --check
```

1. Start with the public Rust method, its Rustdoc and a high-level test. [The source reader](../bindings/src/rust_api.rs) uses `syn` to read exported functions, traits and methods, including feature-gated APIs. It reads source before macro expansion.
2. For a new operation that calls Rust, add the owner, arguments, result and short help in [the Rust registry](../crates/graaf-bindings/src/api.rs). Schemars describes each registered schema and its Serde records. Run `cargo run --locked -p graaf-packages --features generate --bin graaf-api` to inspect both the operation contract and the Rust inventory.
3. [Record generation](../scripts/bindings/records.py) names the JSON values, byte spans and variants in the schema. [datamodel-code-generator](https://github.com/datamodel-code-generator/datamodel-code-generator) writes Python `TypedDict` definitions. [json-schema-to-typescript](https://github.com/bcherny/json-schema-to-typescript) writes the TypeScript declarations. The Go and Ruby generators use the same Rust contract for named Go types, variant constants and RBS signatures. Go keeps payloads as `json.RawMessage`. Ruby exposes the same string keys as Serde.
4. [The generator](../scripts/bindings/generate.py) also writes dispatch calls, analysis and edit methods, and reference tables. [The inventory check](../scripts/bindings/reference.py) requires a place for each Rust method. It accounts for local methods, simple fields and Rust-specific hooks. The adapters handle loading, files, checked values, revision identity and language-specific encodings.
5. To change the opening of all five READMEs, edit [the shared introduction](../src/intro.md) and regenerate. Rustdoc includes it directly. RubyGems uses it as plain text. To change a README example, edit its runnable file and regenerate.

The [workspace manifest](../Cargo.toml) sets the package summary and search keywords. Python reads both from Cargo. Ruby uses the summary. Keep both fields in sync in `bindings/typescript/package.json`.

Choose keywords for the format and what the package does. Each published Rust crate includes `graaf` and `graph` alongside terms for its own features. Specify runtime requirements in fields such as `requires-python` and `engines`. CI checks the metadata, READMEs and guides in the built packages and runs the examples.

## Cargo features

`graaf-packages` has an empty default feature set. All binding-specific dependencies are optional. The shared `catalog` feature selects the three packaged graphs. Each adapter enables it automatically.

| Target | Build from the repository root |
| --- | --- |
| PyO3 | `cargo build -p graaf-packages --features python --lib` |
| WebAssembly for TypeScript | `cargo build -p graaf-packages --features typescript --target wasm32-unknown-unknown --lib` |
| WASI for Go | `cargo build -p graaf-packages --features go --target wasm32-wasip1 --bin graaf-wasi` |
| WASI for Ruby | `cargo build -p graaf-packages --features ruby --target wasm32-wasip1 --bin graaf-wasi` |

These commands compile the adapters. Use the language-specific packaging instructions above to install them. [CI checks isolation](../scripts/check-features.sh) and tests the distribution archives.
