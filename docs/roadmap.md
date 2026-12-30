# Graaf roadmap

A change to a graph should be easy to read, to check and to explain. A transit map, an index of source code and an order process all need different rules. Each should be able to use the same graph language without inheriting another application's vocabulary.

Graaf describes finite, typed, directed multigraphs. The host chooses the schema. Each arrow contributes exactly one connection, ordered as written. Structural relationships participate in topology. Only routes and outcomes describe possible execution. Applications own execution and mandatory policy.

These milestones describe the first [public release](https://github.com/bosun-ai/graaf-lang/releases/tag/v0.1.0). A milestone includes runnable examples, public API tests, failure diagnostics and documentation. Performance claims require reproducible before and after measurements. Mathematical claims include a Lean 4 model and Rust tests against independent cases. A model proof does not verify the Rust implementation.

## Task 1 — Lossless editing

**Implemented.** [Editing guide](editing.md) · [Acceptance tests](../tests/edit.rs) · [Literal keys](../tests/locations.rs). The editor and location tests pass, including revision checks, all 81 endpoint assignments on a two-arrow chain with three nodes, key renames, [edge payload edits](../tests/execution.rs), comment preservation and CRLF input.

Enable `edit` to retain a checked document and revision, literal keys, typed paths and syntax occurrences. Renaming a shared station, changing one endpoint and inserting a stop preserve unrelated text. Invalid and stale edits fail before an updated document becomes available. A full rewrite is explicit.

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

## Release boundary

The [release guide](releases.md) describes the version, package checks and publication controls. CI runs all five README programs before and after the shortcut is removed. It checks attribution and the MIT license inside each distribution. The [release tests](../scripts/test-release.sh) exercise the first registration tag, later releases and individual retries. Distribution uses short-lived credentials for all five channels. The [install guide](../README.md#install) links to the published packages.
