# Check a Graaf file from the command line

Run `graaf check` before you use a graph. The command reads the file once,
selects a graph type and runs the same Rust checks as the application.
It never runs the graph or loads code named by a file.

## Try it

From a checkout with stable Rust, install the optional CLI and check the
[release example](../bindings/fixtures/publish.graaf).

```sh
cargo install --path bindings --locked --features cli --bin graaf
graaf schemas
graaf check bindings/fixtures/publish.graaf
graaf schema Dag > dag.schema.json
```

`schemas` lists the [registered types](bindings.md#the-shipped-graphs).
The example starts with `Dag {`, so `check` looks for cycles, unreachable
nodes, duplicate edges and unsatisfied requirements. `schema Dag` prints
JSON Schema for the serialized data with graph rules under `x-graaf`.
A JSON Schema validator alone cannot check reachability or custom Rust rules.

## Check a project schema

Use the [code index files](../examples/schema) to try a project without
compiling a Rust type. Run these commands from the repository root.

```sh
graaf check examples/schema/codebase.schema.graaf
graaf check --schema-file examples/schema/codebase.schema.graaf examples/schema/example.graaf
```

The first command compiles the schema. It catches mistakes such as a
repeated endpoint pair. The second command compiles that file once and
checks the graph against it. An error in the definition points to the
schema file. Change `42` to `-1` in the graph and the diagnostic points
to the graph instead.

Use a local `.json` file for the [JSON form of the same definition](schema-files.md).
Check it by itself or pass it to `--schema-file`. The output of
`graaf schema Dag` is JSON Schema for tools and cannot supply these rules.
The CLI never looks up an unregistered graph name on disk or online.

## Use it in CI

When policy matters, require the type. This prevents a file from switching
to a more permissive type by changing its first line.

```sh
graaf check --schema Dag --json bindings/fixtures/publish.graaf
```

Choose either a registered name with `--schema` or a trusted path with
`--schema-file`. A failed check never falls back to another schema.

Success prints `{"ok":true}` and exits with status 0. A graph or schema
error exits with status 1. File and command usage errors exit with status 2.

Without `--json`, graph errors go to standard error with the filename, line,
column and field path. Lines and columns start at one. Columns count Unicode
characters.

Copy `publish.graaf` to `bypass.graaf` and add `-> publish` after `explain`
on the last arrow. The new route reaches `publish` even when the review
fails. Graaf points to `review.pass` and prints the route that bypasses it.

```console
$ graaf check publish.graaf
publish.graaf OK
$ graaf check bypass.graaf
bypass.graaf:4:36: nodes[1].requires: publish requires review.pass
  review -fail-> explain -> publish
```

From the repository root, run `sh scripts/check-cli.sh target/cli-example`
with the installed `graaf` on your path. This replays both checks, compares
the output with this guide and saves the two files, the JSON diagnostic,
the schema and the result of checking a custom graph type.

With `--json`, a graph or file error writes an `error` object to standard
output. Its `document`, `path` and `message` identify the problem. A `span`
is a pair of UTF-8 byte offsets from zero, excluding the end, or `null` when
unavailable. `route` lists the steps that bypassed a requirement. `conflict`
points to an earlier declaration when the reader reports a duplicate.
Usage errors and help follow the usual command-line conventions.

## Bring your own graph type

Enable the `cli` feature on `graaf-bindings`. A Rust host registers the
[types it already reads](bindings.md#bring-a-rust-schema). This example
reuses the [code index](../examples/codebase/schema.rs).

```rust
mod schema;

fn main() -> std::process::ExitCode {
    graaf_bindings::graphs![described; schema::Codebase]
        .registered_only()
        .run_cli()
}
```

This host refuses file schemas before reading their paths. Omit
`.registered_only()` to allow local project schemas alongside your types.
If you register a type named `Schema`, it takes precedence for a
`Schema { ... }` document. An explicit `--schema` always selects a registered type.

Use `graphs![schema::Codebase]` without `described;` if your type does
not derive `JsonSchema`. You can still check files and list types.

Run the [example host](../bindings/examples/codebase-cli.rs) from the repository root.

```sh
cargo run --locked -p graaf-packages --features cli --example codebase-cli -- check examples/codebase/codebase.graaf
cargo run --locked -p graaf-packages --features cli --example codebase-cli -- schema Codebase
```
