# Working on Graaf

Graaf is a generic, strongly typed graph language. Keep it easy to read, fast to load and independent of any one application. Use one vocabulary for node IDs, edge kinds, outcomes and paths across graph syntax, schemas, diagnostics and integrations.

## Public design principles

- Treat Graaf as a finite, typed, directed multigraph language. Application vocabulary, execution, mandatory policy and storage belong to their hosts.
- Exercise new concepts in independent domains. Keep public examples, measurements and fixtures usable from this repository alone.
- Preserve unaffected bytes on document edits. Apply a complete checked change to the revision that produced it. Distinguish syntax occurrences, typed paths and graph identities.
- Keep optional features independent and measure their costs separately. Preserve the default reader's borrowing and adjacency layout.
- Keep [the roadmap](docs/roadmap.md) current with observable acceptance results. Document compatibility and proof limits before release.

## Start with behavior

- Write a failing high-level test through the public Rust API using a real document. Run it before implementing the behavior. Test successful reads, adversarial inputs, exact errors and source locations. Keep round-trip tests for syntax and formatting.
- Use Lean 4 as the sole proof language. Reserve it for mathematical claims and core graph guarantees. State the model, assumptions and limits. Prove soundness and, where claimed, completeness. Check counterexamples and damaged evidence. Keep implementation tests in Rust. Exercise tools, editors and language packages through real consumers. A proof about a model alone does not establish that Rust implements it.
- Run `proofs/check` when graph rules or proofs change. Keep proof tools out of normal builds and graph documents.

## Design around the domain

- Follow domain-driven design. Name each file for the domain concept whose behavior it owns. Put decisions with the type that has the information to make them. Separate graph policy from parsing, storage, I/O and adapters.
- Follow John Ousterhout's guidance on deep modules. Hide representation, algorithms, invariants and changeable decisions behind a small interface. Keep helpers private. Avoid forwarding layers and exposing internals for tests.
- `lib.rs` and `mod.rs` may only declare modules and export or re-export the minimal contract used elsewhere. Keep all behavior and types in domain files. Proc-macro exports must be at the crate root in Rust. Keep those entries to the required export declarations and put expansion logic in domain files.
- Create a dedicated crate when it gives a domain its own clear responsibility and improves the dependency direction, optionality or reuse. Keep implementation details within their owner.
- Parse into strong types that enforce their own invariants. Prefer small direct constructors such as `new` or `try_new` and conversions such as `TryFrom`. Avoid `.build()` ceremonies. Keep invalid states unrepresentable and never release a partially checked graph.
- Each arrow adds one edge in source order. Keep the kind and its data on that arrow. Never inherit a kind across a chain or infer extra edges. The schema owns the vocabulary, payload shapes, permitted endpoints and default.
- All edges contribute to topology. A structural relationship never schedules work. A route permits a transition. Only an outcome can name a required result. A requirement checks every arrival without changing routes. The host owns the actual results and mandatory policy. Return a useful counterexample or explain what cannot be proved.
- Keep host types and Serde derives as the source of truth. Keep the graph model independent of its text representation. Keep schema interop and graph-library adapters optional, with dedicated crates where appropriate. Avoid duplicating field names, payload types or application-specific rules.

## Errors and paths

- Define all Rust errors with `thiserror`. Preserve structured causes and context. Avoid string-only errors and manual `Error` implementations.
- Every error must identify the affected path. Every parse error must **also** carry the document path, the most specific known field or element path, and the source range when available. Preserve these through all conversions. Report the actual file path for file input. Give in-memory input a meaningful source name and use an explicit root for failures before a field is known.
- Assert these paths in tests. Diagnostics should tell the author what failed, where, and how to find the offending route.

## Performance and delivery

- Use [scoped Conventional Commits](CONTRIBUTING.md#commits-and-pull-requests) for every commit and PR title. Use the main crate name without `graaf-` or name the component directly. Start each PR description with the primary component followed by any others affected.
- Include a short `Proof` section in each pull request. Link the tests and CI output that show the change works. Include a way to replay it, generated examples for visible behavior and measurements for performance-sensitive changes. Identify any local-only checks and keep private inputs out of public artifacts.
- Treat memory layout as part of graph design. Prefer compact indices, ordered contiguous adjacency, borrowed data and traversal without recursion. Avoid needless allocations, copies, repeated scans and conversions. Measure time, peak memory and retained memory on representative graphs before claiming improvements. Keep relationship constraints in static schema data and graph payloads in the host’s types. Exercise both plain and named arrows in the parser benchmarks.
- All crates inherit the workspace lints. Pedantic Clippy lints are errors. Add dependencies through Cargo. Run the same checks as CI before handoff.

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo test --workspace --all-features --locked
cargo test -p graaf-benchmarks --benches --locked
sh scripts/check-features.sh
python3 -m pip install --group generate
npm ci --ignore-scripts --prefix bindings/typescript
python3 scripts/bindings/generate.py --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
RUSTDOCFLAGS="-D warnings -D missing-docs" cargo doc --workspace --no-deps --locked
RUSTDOCFLAGS="-D warnings -D missing-docs" cargo doc --workspace --no-deps --all-features --locked
proofs/check
```

Use the public Rust API as the source for vocabulary, module paths and method ownership in every package. Keep graph queries on the analysis view, edits on the document and comparisons under `diff`. Generate types and repeatable calls from Rust. Keep generated source and signatures in `codegen/` directories and handwritten code outside them. Account for each public Rust method in the package reference, as a data field or as a Rust host hook. Test the same use case in Rust and each installed language package.

Keep all foreign runtimes behind independent, opt-in features in `bindings/`. Run the shared fixture and failure cases through the installed packages when an adapter or its wire contract changes. Use [the release guide](docs/releases.md) to check artifacts locally. Do not publish from a development checkout.

Update the user guide and runnable examples with any public syntax or API change. Keep package publication and GitHub releases disabled until the owner explicitly approves a release.
