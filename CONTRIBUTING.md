# Contributing to Graaf

Start with a graph that shows the behavior you want. A small transit map or a call graph often exposes assumptions that are easy to miss in a workflow.

1. Use a recent stable Rust toolchain. Clone the repository and run `cargo test --workspace --locked`. The reader needs neither Lean nor a foreign runtime.
2. Add a failing test in [tests](tests/) using the API a caller would use. Include the document name, field path and byte range for a rejected input. Exercise at least one host outside the motivating domain.
3. Put decisions in the module that owns the relevant data. Host-specific behavior belongs in typed schemas, callbacks and adapters. Keep `lib.rs` and `mod.rs` for exports. See the [design principles](AGENTS.md).
4. Update an executable [example](examples/) and the [guide](docs/format.md) when a public contract changes. Document how old input reads and how new output looks. Mark experimental behavior and explain the cost.
5. Run the [same checks as CI](AGENTS.md#performance-and-delivery). Include the failing example and results in the pull request. Never include private fixtures, access tokens or user documents.

## Commits and pull requests

Use `type(component): summary` for commits and pull request titles. Choose
the component that owns the change. For a Rust crate, drop `graaf-` from its
package name. For example, a change to `graaf-edit` might be
`fix(edit): preserve comments after a rename`. For other work, name the
component directly, as in `test(tree-sitter): cover unfinished strings`.

Start the description with the primary component and list any others the
reader should know about. For example, a formatter change exposed through
the bindings could start with **Components** · `edit` · `format` · `bindings`.
Keep the scoped title when squash merging.

## Rust documentation

Explain what a caller can do with each public item. Document when a function can fail, the order of returned items and what an index refers to. Link related items with Rust paths such as ``[`Checked::outgoing`]``. Show a small example with an assertion. Use `no_run` for code that needs a local file or another external resource.

The `rustdoc` check rejects missing public docs, broken Rust links and other rustdoc warnings with default and all features. [Run both checks locally](AGENTS.md#performance-and-delivery). The workspace tests run the examples in both configurations. To run just the examples, use `cargo test --workspace --doc --locked` and repeat with `--all-features`.

## Graph claims

State which edges and which starting vertices are included, how retries change facts, and what the host must guarantee. Use the exact Lean 4 version in [lean-toolchain](proofs/lean-toolchain). Run `proofs/check` from the root. The [proof guide](proofs/README.md) explains the independent model, case tables and axiom check. Include a counterexample to an incorrect rule. Keep Rust tests for implementation behavior.

## Performance and packages

Use the [benchmark guide](docs/benchmarks.md) to compare the same workloads on the same machine. Record the input size and distinguish elapsed time, total allocation, peak heap and retained bytes. Check the [installed runtime packages](docs/bindings.md) when a shared schema or diagnostic changes. Run [local package checks](docs/releases.md#check-without-publishing) without publishing.

Keep the Rust names and the modules or types that own each call. Check the [package reference](scripts/bindings/reference.py) when changing a Rust export. Change the [Rust operation list](crates/graaf-bindings/src/api.rs) or the relevant Rust data type first. [Install the type generators](docs/bindings.md#regenerate-the-packages) and regenerate the language packages with `python3 scripts/bindings/generate.py`. Commit the generated source and signatures under each package’s `codegen/` directories. Keep handwritten modules outside them. For an example change, edit the runnable file in the language's directory and regenerate its README.

See [compatibility](docs/compatibility.md) and [security reporting](SECURITY.md).
