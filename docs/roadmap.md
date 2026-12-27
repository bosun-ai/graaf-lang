# Graaf roadmap

A change to a graph should be easy to read, to check and to explain. A transit map, an index of source code and an order process all need different rules. Each should be able to use the same graph language without inheriting another application's vocabulary.

Graaf describes finite, typed, directed multigraphs. The host chooses the schema. Each arrow contributes exactly one connection, ordered as written. Structural relationships participate in topology. Only routes and outcomes describe possible execution. Applications own execution and mandatory policy.

The following milestones track work towards the first open-source release. A milestone includes runnable examples, public API tests, failure diagnostics and documentation. Performance claims require reproducible before and after measurements. Mathematical claims include a Lean 4 model and Rust tests against independent cases. A model proof does not verify the Rust implementation.

## Task 1 — Lossless editing

**Implemented.** [Editing guide](editing.md) · [Acceptance tests](../tests/edit.rs) · [Literal keys](../tests/locations.rs). The editor and location tests pass, including revision checks, shared endpoints and CRLF input. Add an optional `edit` feature and `graaf-edit`. Retain source text, typed paths, syntax occurrences, a revision and a checked graph together. Support node and edge edits, chain insertion, host references, atomic application and explicit rewrite previews. Preserve all unaffected bytes.

Rename the middle stop of a chain and update references once. Keep comments, line endings and unrelated strings. Reject stale or invalid changes. Distinguish literal map keys from nested fields and sequence positions.

## Task 2 — Graph analysis

**Implemented.** [Analysis guide](analysis.md) · [Verification](../tests/analysis.rs). Rust matched Lean on 512 three-vertex graphs. The iterative traversal also passed a 20,000-vertex chain with a self-loop. Expose typed positions and ordered traversal on checked graphs. Add `graaf-analysis` with optional reverse and ID indexes, selected relationship traversal, reachability, shortest paths, cycle witnesses, topological order, strong components, dominance and lazy simple paths with caller limits.

Test disconnected graphs, absent entry points, cycles, parallel edges, deep chains and filtered views. Preserve the default reader's compact index. Explain costs and prove graph claims.

## Task 3 — Proof queries

**Implemented.** [Policy guide](queries.md) · [Caller queries](../tests/queries.rs) · [Conjunctions](../tests/conjunctions.rs). Rust agrees with Lean on 4,096 single facts and 1,024 pairs. The axiom audit passes on 210 theorems. Let callers test reachability, checkpoints, acyclicity and arrival facts independently of the clauses in a document. Return evidence, a replayable counterexample, an unreachable target or an unsupported model. Add nonempty conjunctions such as `requires [payment.authorized, stock.reserved]` while preserving single facts. A conjunction checks every arrival and introduces no synchronization.

Exercise bypasses, retries, disconnected targets and structural edges. Compare against Lean-generated cases. Prepare a release candidate after this milestone and continue the remaining features independently.

## Task 4 — Schema interoperability

**Implemented.** [Schema guide](schema.md) · [Transit tests](../tests/edge_identity.rs) · [Bindings](bindings.md). All three runtimes read the shared structural and conjunction fixtures. Rust tests, Go race checks and the 225-theorem audit passed. Allow a schema to supply edge identity. Report both conflicting locations. Preserve parallel edges and the existing ordered-pair rule. Derive descriptions, permitted endpoints, payloads, defaults, examples and host rules from one schema. Expose editor suggestions and a structural `Multigraph` in the packaged runtimes.

Exercise a transit map, order process and source index, including renamed and flattened Serde fields. Check all installed packages against shared fixtures.

## Task 5 — Semantic differences

**Implemented.** [Guide](differences.md) · [Acceptance tests](../tests/diff.rs). The suite passes across explicit renames, stable host keys, changed policies, and 961 comparisons with the Lean multigraph model. Add optional `graaf-diff` for checked graphs. Report graph, node and edge changes, order and multiplicity, explicit renames and changing guarantees. Separate typed comparison, serialization and human output.

Compare reformatted documents, parallel edges, changed obligations and an edit followed by its inverse.

## Task 6 — Streaming output

**Planned.** Share formatting between `to_writer` and `to_string`. Stream members in declaration order, retain chain formatting and provide paths on write failures. Compare identical bytes, throughput, allocations and peak and retained heap on small examples and large synthetic graphs.

Before publication, check the MIT archives, feature isolation, bindings, documentation, release workflows and repository history. See [the release guide](releases.md). Publication and repository visibility require separate authorization.
