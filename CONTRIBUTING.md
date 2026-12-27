# Contributing to Graaf

Start with a graph that shows the behavior you want. A small transit map or a call graph often exposes assumptions that are easy to miss in a workflow.

1. Use a recent stable Rust toolchain. Clone the repository and run `cargo test --workspace --locked`. The reader needs neither Lean nor a foreign runtime.
2. Add a failing test in [tests](tests/) using the API a caller would use. Include the document name, field path and byte range for a rejected input. Exercise at least one host outside the motivating domain.
3. Put decisions in the module that owns the relevant data. Host-specific behavior belongs in typed schemas, callbacks and adapters. Keep `lib.rs` and `mod.rs` for exports. See the [design principles](AGENTS.md).
4. Update an executable [example](examples/) and the [guide](docs/format.md) when a public contract changes. Document how old input reads and how new output looks. Mark experimental behavior and explain the cost.
5. Run the [same checks as CI](AGENTS.md#performance-and-delivery). Use Conventional Commits and include the failing example and results in the pull request. Never include private fixtures, access tokens or user documents.

## Graph claims

State which edges and which starting vertices are included, how retries change facts, and what the host must guarantee. Use the exact Lean 4 version in [lean-toolchain](proofs/lean-toolchain). Run `proofs/check` from the root. The [proof guide](proofs/README.md) explains the independent model, case tables and axiom check. Include a counterexample to an incorrect rule. Keep Rust tests for implementation behavior.

## Performance and packages

Use the [benchmark guide](docs/benchmarks.md) to compare the same workloads on the same machine. Record the input size and distinguish elapsed time, total allocation, peak heap and retained bytes. Check the [installed runtime packages](docs/bindings.md) when a shared schema or diagnostic changes. Run [local package checks](docs/releases.md#check-without-publishing) without publishing.

See [compatibility](docs/compatibility.md) and [security reporting](SECURITY.md).
