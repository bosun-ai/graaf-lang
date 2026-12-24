# Working on Graaf

Start a behavior change with a failing high-level test that uses the public Rust API and a real graph document. Run it before implementing the change. Check the user-visible error and source range for invalid text. Keep a round-trip test when changing formatting or syntax.

Keep graph identity and topology independent of the text format. Domain vocabulary lives on host types. Keep Schemars and graph-library adapters optional for the application. Avoid duplicating Serde field names or payload types.

All crates inherit the workspace lint configuration. Pedantic Clippy lints are errors. Run the same checks as CI before handing off changes.

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked
```

Update the user guide and runnable examples with any public syntax or API change. Use Conventional Commits. Keep the repository private.
