# Graaf roadmap

A change to a graph should be easy to read, to check and to explain. A transit map, an index of source code and an order process all need different rules. Each should be able to use the same graph language without inheriting another application's vocabulary.

Graaf describes finite, typed, directed multigraphs. The host chooses the schema. Each arrow contributes exactly one connection, ordered as written. Structural relationships participate in topology. Only routes and outcomes describe possible execution. Applications own execution and mandatory policy.

These milestones describe the first [public release](https://github.com/bosun-ai/graaf-lang/releases/tag/v0.1.0). A milestone includes runnable examples, public API tests, failure diagnostics and documentation. Performance claims require reproducible before and after measurements. Mathematical claims include a Lean 4 model and Rust tests against independent cases. A model proof does not verify the Rust implementation.

## Sharing a project schema

[Write the schema in Graaf](schema-files.md), then read it in Rust, Python, TypeScript, Go or Ruby. The [reader tests](../tests/schema_files.rs) and [package fixture](../bindings/fixtures/library.schema.graaf) exercise field types, exact endpoint pairs, graph rules and diagnostics. The [benchmarks](benchmarks.md#reading-a-project-schema) measure schema loading separately from reading a graph.

## Editing a partial document

The [Tree-sitter grammar](../grammars/tree-sitter-graaf) recognizes Graaf while you type.
CI checks its syntax trees, highlighting, queries and incremental edits against the
[grammar tests](../grammars/tree-sitter-graaf/test) and parses the examples and package fixtures.

## Task 1 — Lossless editing

**Implemented.** [Editing guide](editing.md) · [Acceptance tests](../tests/edit.rs) · [Literal keys](../tests/locations.rs). The editor and location tests pass, including revision checks, all 81 endpoint assignments on a two-arrow chain with three nodes, key renames, [edge payload edits](../tests/execution.rs), comment preservation and CRLF input.

Enable `edit` to retain a checked document and revision, literal keys, typed paths and syntax occurrences. Renaming a shared station, changing one endpoint and inserting a stop preserve unrelated text. Invalid and stale edits fail before an updated document becomes available. A full rewrite is explicit.

[Source formatting](editing.md#format-a-document) keeps comments and returns a checked revision. The [formatting tests](../tests/document_format.rs) move a comment through every gap in a release graph and check a second pass, typed chains, template strings and changing Serde defaults. All four language packages expose the same operation on a document.

## Task 2 — Graph analysis

**Implemented.** [Analysis guide](analysis.md) · [Verification](../tests/analysis.rs). Rust matched Lean on 512 three-vertex graphs. The iterative traversal also passed a 20,000-vertex chain with a self-loop.

The checked graph exposes dense positions and ordered links. Enable `analysis` for lazy ID and reverse indexes, selected relationships, reachability, shortest paths, cycle witnesses, topological order, strong components, dominance and simple paths with caller limits. The default adjacency layout stays compact.

## Task 3 — Proof queries

**Implemented.** [Policy guide](queries.md) · [Caller queries](../tests/queries.rs) · [Conjunctions](../tests/conjunctions.rs). Rust agrees with Lean on 4,096 single facts and 1,024 pairs. The axiom audit passes on 210 theorems.

Enable `proofs` for independent reachability, checkpoint, acyclicity and arrival queries. A query returns evidence, a replayable counterexample, an unreachable target or an unsupported model. Single requirements retain their spelling. A clause such as `requires [payment.authorized, stock.reserved]` checks every arrival without adding synchronization.

## Task 4 — Schema interoperability

**Implemented.** [Schema guide](schema.md) · [Transit tests](../tests/edge_identity.rs) · [Bindings](bindings.md). All four runtimes read the shared structural and conjunction fixtures. Rust tests, Go race checks and the 225-theorem audit passed.

Schemas select edge identity and expose both conflicting locations. The public metadata covers descriptions, endpoint rules, payloads, defaults and examples. The packaged runtimes support an entry-free structural multigraph, including parallel links.

## Task 5 — Semantic differences

**Implemented.** [Guide](differences.md) · [Acceptance tests](../tests/diff.rs). The suite passes across explicit renames, stable host keys, changed policies, and 961 comparisons with the Lean multigraph model.

Enable `diff` to compare typed fields, order, multiplicity, explicit renames and changing guarantees. Generated documents can use host-supplied stable identities. Human summaries and serializable reports use the same result.

## Task 6 — Streaming output

**Implemented.** [Streaming](format.md#streaming-output) · [Measurements](benchmarks.md#streaming-output) · [Tests](../tests/writer.rs). All eight fixtures matched the previous bytes. The 100,000-edge writer peaked at 2,064 tracked bytes with an in-memory sink. The Lean audit checks 245 theorems.

The writer streams declarations in order, preserves chain formatting and reports a field or row on failure. Both formatting APIs share one rendering path.

## Task 7 — Ordinary Rust fields

**Implemented.** [Field guide](schema.md#ordinary-rust-fields) · [Calibration example](../examples/fields/) · [Field tests](../tests/fields.rs).

The value type of a map can define how to read and write a short declaration. The parser, writer, schema export and editor share the same Serde names. A flattened record can expose several maps with different meanings.

## Highlighting Graaf on the web

The [TextMate grammar](../grammars/graaf.tmLanguage.json) ships as a
[standalone npm export](../bindings/typescript/README.md#highlight-graaf-in-a-web-page).
The package tests tokenize the examples and fixtures with both Shiki engines
and import the grammar without WebAssembly.

For a visual check, run the [browser test](../bindings/typescript/browser/check.mjs)
from a checkout set up for the [npm package](releases.md). Set `CHROME_PATH`
if Chrome or Chromium lives outside `/usr/bin/google-chrome`.

```sh
cd bindings/typescript
npm ci --ignore-scripts
sh pack.sh
sh test-package.sh "$PWD"/dist/*.tgz
node browser/check.mjs
```

Open `dist/highlighting/preview.html` to see the code index in light and dark
themes. The `textmate` PR artifact also has a screenshot, a graph written
by Graaf and the seven samples in `samples.json`.

Each offline Chromium page imports the bundle and highlights the first example.
Then the JavaScript engine receives 128 characters at a time. At each update,
reusing the state of completed lines must give the same HTML as starting over.
Timings cover the import through first highlight and both ways of generating
the full stream. Network, layout, paint and host editor work are excluded.

## Task 8 — Typed language packages

**Implemented.** [Package guide](bindings.md) · [Rust host tests](../bindings/tests/tools.rs) · [Generator](../scripts/bindings/generate.py).

Python, TypeScript, Go and Ruby follow Rust’s public modules, method owners and record definitions. CI checks the Rust inventory, generated calls and types, README examples and documented method paths. The package checks exercise a policy counterexample and verify that the shipped guides match this revision.

## Typed graphs

An application can [derive a graph from Rust types](schema.md) or
[load a graph schema from a file](schema-files.md). An author who writes
the same graph either way should get the same help with a field, the same
path through the graph and the same location for a mistake. Keep application
checks in the host. A tool should say which checks it can run.

The following changes are in delivery order. Each row gives an example to
test. Ship independent changes separately and merge prerequisites first.

| Step | Goal | How to tell it works |
| --- | --- | --- |
| 1 | Bring the command line and source formatter up to date | Check a registered graph. Format a schema and a [positional record](format.md#one-positional-field) twice without losing comments. |
| 2 | Run [analysis](analysis.md) on a graph read with a project schema | Find the same path and source arrows as the Rust example, using the existing adjacency index. |
| 3 | Check a project from the command line | Select a local schema explicitly. A duplicate declaration points into the schema. A wrong value points into the graph. |
| 4 | Describe positional fields and string choices in a schema file | Read both spellings of a record. Reject the same misspelled relationship value in the [code index](../examples/codebase/schema.rs) and its [file schema](../examples/codebase/codebase.schema.graaf). |
| 5 | Share completion and source inspection across editors | Suggest only unused fields. Locate an arrow to a missing node and offer a repair before the graph can pass its checks. |
| 6 | Share endpoint constraints across the graph | Compare retained memory, peak memory and read time on the [100,000-edge example](benchmarks.md). Preserve error order and locations. |
| 7 | Explain the impact of a schema change | [Compare](differences.md) two schemas. Narrow a line number from `u32` to `u8` and show why one file still accepts 42 and another rejects 420. Report which files were checked. |
| 8 | Open the schema and its instance together in Neovim | Complete an arrow, jump to its declaration and see a diagnostic change after editing the schema. |

Use the same examples in Rust and the [language packages](bindings.md).
Prefer a named field when the reader would need to guess what an argument means.
Try optional fields, defaults, reusable records and collections against real
examples before extending the type vocabulary.

## Developer tooling

Editors should use the vocabulary and checks of the program that reads the graph.
The list below tracks individual integrations and their prerequisites.

| Step | What a user can do | Builds on |
| --- | --- | --- |
| 1 | [Complete destinations](format.md#completing-a-connection) after a plain or typed arrow, including midway through a chain | [Code index](../tests/edge_kinds.rs), [workflows](../tests/execution.rs) and [host bindings](../bindings/tests/host.rs) |
| 2 | Complete nested fields and typed values with documentation from the active schema | 1, schema interop |
| 3 | Parse incomplete documents and highlight them with Tree-sitter | Existing language examples |
| 4 | Highlight and fold files and fenced examples in Neovim | 3 |
| 5 | Use a standalone TextMate grammar from a web page or editor | Existing language examples |
| 6 | Check files against registered types or project schemas and export a registered type for editor hints | Graph registry and schema reader |
| 7 | Get errors, completion and hover in Neovim through a language server | 2, 4, 6 |
| 8 | Navigate, rename and repair references in a checked revision | 7, document editing |
| 9 | Install a VS Code or Cursor extension | 5, 7 |
| 10 | Use the same tooling with Zed and Helix | 3, 7 |
| 11 | Format a checked document without losing comments or changing its data | Document editing and the writer |
| 12 | Get offline hints from exported schemas, with full checks supplied by a native host | 2, 7 |
| 13 | Explore a graph and jump to its source with `graaf view` | 6, analysis |
| 14 | Select a failing route in an editor preview | 8, 13 |
| 15 | Try and share examples in a browser playground | 5, 13, WebAssembly bindings |
| 16 | Review changed connections and guarantees with `graaf diff` | 6, semantic differences |
| 17 | Run checks and compare revisions in GitHub Actions | 6, 16 |

Expose formatting through the CLI and language server once those consumers exist.
Host applications can adopt completion, highlighting, checking and formatting separately.
Keep their schemas and tests in their own repositories. Measure web startup and streamed
rendering before replacing an existing highlighter. Offer a configuration schema to
SchemaStore if a configuration file becomes necessary, and pursue GitHub Linguist
support when public adoption meets its criteria.

## Release boundary

The [release guide](releases.md) describes the version, package checks and publication controls. CI runs all five README programs before and after the shortcut is removed. It checks attribution and the MIT license inside each distribution. The [release tests](../scripts/test-release.sh) exercise the first registration tag, later releases and individual retries. Distribution uses short-lived credentials for all five channels. The [install guide](../README.md#install) links to the published packages.
