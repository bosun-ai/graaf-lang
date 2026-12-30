# Writing a Graaf document

A document contains one graph. The name before the opening brace identifies the graph type. The consuming program chooses a [project schema written in Graaf](schema-files.md) or a [Rust type](schema.md). The name must match the chosen schema.

```text
Pipeline {
    title: "Ship 🚀"
    params {
        dest: Path
        log: Path?
        workers: Count = 2 with { description: "Parallel jobs" }
    }
    entry: check

    check: ShellCommand("cargo test") with { label: "Verify" }
    review: Review { reviewers: ["Ada", "Grace"], needed: 2 }
    release: ShellCommand("ship")
    notify: ShellCommand("explain")

    check -success-> review -> release
    check -failure-> notify
}
```

The [pipeline test](../tests/pipeline.rs) supplies this vocabulary. `Review`, `Path`, `success` and `params` come from the host. A different schema can use different names.

## Reading the graph

- `check: ShellCommand("cargo test")` declares a node. Its ID is `check`. The string is the payload of the Rust enum variant `ShellCommand`.
- `with { label: "Verify" }` belongs to the enclosing node. The same field name may appear inside the action and on its enclosing node. Metadata cannot replace the ID or inject another action.
- `entry: check` points to the host's entry field. A schema without an entry can describe an empty graph, multiple components or isolated nodes.
- `check -success-> review -> release` adds two edges in order. The first names its kind. The second uses the schema’s default.
- `a -> b { minutes: 3 } -> c { minutes: 6 }` associates data with each individual edge. Metadata cannot replace endpoints or a kind already written on an arrow.
- Declarations can appear before or after their references. Reordering connections may change what a consumer does. The formatter preserves node order and edge order separately.

A node named `entry` needs the explicit form `node entry: Interchange` in a graph with an entry field. Ordinary references still use `entry`, as in `entry -> museum`. A graph field and a node can share a name because node declarations have an uppercase kind following the colon.

## Named arrows

The schema defines each relationship’s name, data and permitted endpoints. Use a space before a named arrow. In `src-file -declares { line: 12 }-> parse` the first dash belongs to an ID. The next starts an edge.

| Form | Meaning |
| --- | --- |
| `a -> b` | Plain connection, or the default kind in a typed schema |
| `src -contains-> file` | Unit variant without a payload |
| `file -references(23)-> symbol` | Newtype variant carrying one value |
| `file -declares { line: 12 }-> symbol` | Record variant with named fields |
| `a -train(120)-> b { platform: 3 }` | A value on the kind and a separate field on the edge |

In `api -publishes-> queue -delivers-> worker -writes-> db` there are three directed edges. Each arrow applies only to its two neighbors. No kind carries over and the reader infers no additional edges. The [chain model](../proofs/Graaf/Chain.lean) proves that splitting a chain at a shared ID preserves the ordered connections. Forward references work in each form.

The [code index](../examples/codebase/codebase.graaf) uses `file -declares { line: 12 }-> parse` to connect a `File` to a `Symbol` at a particular line. An unknown kind, missing payload, wrong scalar type or disallowed endpoint fails the read. The [schema guide](schema.md#edge-kinds) shows how to define these rules.

Older documents may use `review.fail -> explain` for a unit outcome or route. The formatter writes `review -fail-> explain`. Structural relationships and payloads use the named arrow form. The dot in `requires review.pass` still names a result.

## Required results

A schema with a requirement field can ask for one named result or a [nonempty list of results](queries.md) on a node. Place `requires` after the payload and before `with`. A line break is fine.

```text
publish: Run("ship") requires review.pass with { label: "Publish" }
```

The step must be reachable and every route to it must have `pass` as the latest result of `review`. This adds no edge. A later review replaces the result. Both the producer ID and result are checked, including forward references. Only actual results can be required. Read the [release example](contracts.md) for retry and routing semantics.

## Data

Records use braces, lists use brackets and strings use JSON escapes. Record keys can be identifiers or quoted strings. Lists require commas. Other declarations need whitespace or a comma between them. Trailing commas are allowed. Use `//` for line comments outside strings.

Numbers use JSON number syntax. The host can require an integer, a particular width or a custom deserializer. Strings such as `"true"` remain strings. Only `true`, `false` and `null` are bare scalar words. Time, duration and other domain-specific values can be represented by strings and decoded by the host.

Use triple quotes for multiline text. Backslashes, quotes, braces and comment markers inside are literal.

```text
check: ShellCommand("""
    set -e
    cargo fmt --all -- --check
    cargo test
    """)
```

For a block that starts with a newline and closes on its own line, the first newline and the newline before the closing delimiter are framing. The whitespace before the closing delimiter is removed from each line that starts with that exact prefix. Line breaks in this form become LF on both Windows and Unix. Add a blank line before the closing delimiter to retain a final newline. To include a literal carriage return, write `"first\r\nsecond"` in a regular string. The formatter uses a JSON string when the value contains a carriage return.

If the text contains three consecutive double quotes, open and close the block with a longer run of quotes. Put the opening quotes on their own line after the field name. The formatter chooses the shortest delimiter that works. Six consecutive quotes (`""""""`) always mean an empty string, so use seven to enclose a run of five or six.

```graaf
script: """"
    print("""Hello from the script""")
    """"
```

### Folding one long paragraph

Use `>"""` to put one long paragraph on several lines. Between adjacent nonempty lines the reader supplies one space. Each empty line contributes one newline. The opening and closing lines and indentation follow the same rules as literal blocks.

```graaf
description: >"""
    Read the open issues and summarize the changes
    for {{ audience | default(value="the maintainers") }}.
    """
```

The result is one sentence without a line break. Graaf leaves the braces and their contents alone. It never evaluates expressions.

The formatter folds only a paragraph that is too long for its line and has no line break of its own, apart from one at the end. It writes any other text with line breaks as a literal `"""` block and never wraps those lines. An empty line inside a block that the formatter wrote is therefore always an empty line in the text. A folded block that you wrote with several paragraphs becomes a literal block with the same value. Edits elsewhere in a document leave it as it is.

The formatter aims for 100 characters including indentation. It breaks a paragraph at single spaces between words. URLs, quoted spans, expressions in braces and inline code can extend past the margin. A paragraph with a `{% %}` or `{# #}` tag, a code fence, a heredoc or three double quotes stays whole. So does one that starts with a space or `#!`. A paragraph with no safe place to break stays a regular string, or becomes a literal block if it ends with a newline. Formatting can change the spelling of a string but always preserves the decoded value. [Round-trip tests](../tests/pipeline.rs) cover both writer APIs.

## Short declarations

Ordinary data uses `field: value`, including `name: "Night camera"` and `labels: { camera: "front" }`. A [map whose value type defines a declaration](schema.md#ordinary-rust-fields) supports a second spelling. The [calibration graph](../examples/fields/calibration.graaf) uses the following form.

```graaf
limits {
    width: Pixels
    height: Pixels?
    burst: Frames = 5
}
```

| Declaration | Equivalent record in this schema |
| --- | --- |
| `width: Pixels` | `width: { unit: "Pixels", enforced: true }` |
| `height: Pixels?` | `height: { unit: "Pixels", enforced: false }` |
| `burst: Frames = 5` | `burst: { unit: "Frames", enforced: false, ceiling: 5 }` |

A default makes the declaration optional. Combining `?` and `=` is an error. If the record has additional members, supply them with `with { description: "..." }`. The type name and the default are decoded by their respective Rust fields. When the default is an arbitrary JSON value, the host decides whether it fits the named type.

The writer uses the full map with a colon, such as `limits: { burst: { unit: "Frames", enforced: true, ceiling: 5 } }`, if any entry needs information the shorthand cannot express. Other fields can keep their short form.

## Grammar

This is a guide to the parser. `id` matches `[A-Za-z_][A-Za-z0-9_-]*`. A dash followed by `>` starts an arrow. `Kind` starts with an uppercase ASCII letter. Whitespace, optional record commas and comments are omitted below for clarity.

```text
document   = id "{" statement* "}"
statement  = entry | node | chain | declarations | field
entry      = "entry" ":" id
node       = ["node"] id ":" Kind [ "(" value ")" | record ] [requirement] [metadata]
requirement = "requires" (fact | "[" fact { "," fact } [","] "]")
fact        = id "." id
chain      = id ( arrow id [record] )+
arrow      = "->" | "-" id [ "(" value ")" | record ] "->" | "." id "->"
declarations = id "{" ( key ":" id ["?" | "=" value] [metadata] )* "}"
metadata   = "with" record
field      = id ":" value
record     = "{" (key ":" value)* "}"
key        = id | string
list       = "[" [value ("," value)* [","]] "]"
value      = record | list | string | number | "true" | "false" | "null"
```

The schema specifies which fields offer short declarations, whether an entry exists and whether a kind is a unit variant or needs a payload. The raw names of the node and edge lists are reserved. Only nested records allow quoted field names. A leading UTF-8 byte order mark is accepted. Data nesting depth is limited to 64. Edge chains and graph walks use iteration.

## Formatting and diagnostics

`graaf::to_string` groups data fields, node declarations, edges and any footer fields. It sorts map entries, wraps long lists and retains payload strings. It discards comments and formatting choices. It may join consecutive edges when the result expands to the same sequence of connections.

`from_file` and `from_str_at` preserve the document path. Plain `from_str` labels the document `<memory>`. Inspect `error.document()` and `error.path()` separately. The field path uses the Serde names, with `$` for the whole graph. `error.route()` gives the source spans of a failing route in traversal order.

`Error::span()` gives a half-open UTF-8 byte range. Use `source.get(error.span())` to see the offending text. The range can be empty at end of file or during serialization. A misspelled field points to its key. A type mismatch points to the supplied value. If a required field is absent, its enclosing record is the closest authored location. For a node that means the kind, even when the opening brace is on a different line. A missing graph field points to the graph name. When a custom deserializer discards a field path, the reader uses the nearest known owner.

For field locations after parsing, use `from_str_with_spans`. Its keys use Serde field names such as `jobs[0].shell_command` or `links[1].target`. This map is for diagnostics. Literal keys containing path syntax use brackets and JSON quotes. For example, `labels[0]` and `["labels[0]"]` identify different values. Use `Segment::path` to build a key without ambiguity.

## Streaming output

Use `graaf::to_writer(&mut writer, graph)` with any `std::io::Write` destination. [Run the example](../examples/stream.rs) with `cargo run --example stream`. It writes the same UTF-8 bytes as `to_string`, including the final newline. Both use the same formatter and preserve declaration order, payloads, arrow kinds and chain wrapping.

```rust
let mut output = std::io::BufWriter::new(file);
graaf::to_writer(&mut output, checked.graph())?;
std::io::Write::flush(&mut output)?;
```

The caller controls flushing. A short write is retried. A failed write includes the graph field or collection index and keeps the underlying I/O error. Use `error.in_document(path)` when the destination has a name. A failure may leave a prefix in the destination. Stage output before replacing an existing file.

The writer visits the root Serde record for metadata, then nodes, then edges. This allows flattened records and fields declared in a different order. Normal derives encode each member once. Custom serializers must select the same fields and order on each visit. The serialized collection lengths must match the typed graph.

The streaming path retains graph-level metadata, one encoded member at a time, the previous target and a reusable text buffer. Large metadata or a single large payload can dominate memory. The string path also retains the output. See the [measurements](benchmarks.md#streaming-output) and [failure cases](../tests/writer.rs).

## Completing a document

Pass the text before the cursor, including a partial word. For a [project schema](schema-files.md), call `schema.complete(prefix)`. For a Rust graph, generate its data schema once and reuse it while the user types.

```rust
let schema = graaf_schemars::schema_for::<Codebase>();
let prefix = r#"Codebase { parse: Symbol("parse") parse -uses { kind: "call", "#;
let items = graaf::complete::<Codebase>(prefix, schema.as_value());
assert_eq!(items[0].insert_text, "site_count");
```

Filter the suggestions by `label`. Insert `insert_text` to keep quotes around a string choice or an unusual key. The editor owns the replacement range, spaces and punctuation. Show `detail` and `documentation` when available. The [code index example](../examples/codebase/main.rs) sends the suggestions to Neovim as JSON. Typing `ca` after `kind:` offers `"call"` with the quotes included.

Graaf follows local references in the data schema, including recursive records, lists, maps and variants. It skips fields already supplied by an argument or by the author. A map with arbitrary keys needs the host to suggest particular names. Only the reader can check the final graph.

Use `graaf::expected::<G>(prefix)` or `schema.expected(prefix)` for the lower-level cursor context when adding project information.

| Cursor follows | Suggestion |
| --- | --- |
| `check: Review { need` | `Key { path, excluded }` names the record in the Serde schema and the fields already used or reserved by Graaf |
| `check: Review { reviewers: [` | `Value(path)` identifies the value under the cursor, including its list index |
| `check: Sh` | `NodeKind { field: Some("check") }` lets the host look up a root field named `check` before offering `schema.kinds` |
| `node check: Sh` | `NodeKind { field: None }` always offers node kinds |
| `title: ` or `params { lang: Path = ` | `Value(path)` looks up a header field or a declaration default in the host schema |
| `check -fa` | `EdgeKind(names)` includes the allowed names for this source, even mid-chain |
| `lib-rs -declares { line: 12 }-> pa` | `EdgeTarget(ids)` lists previously declared nodes allowed at the end of this arrow, in declaration order |
| `limits { burst: Fr` | `FieldType("limits")` identifies the map whose type names the editor can suggest |
| `requires ` or a new element of `requires […]` | `Requirement(ids)` contains the IDs declared so far |
| `requires check.` | `Outcome` uses outcomes from `schema.ports`, or `Outcomes(names)` provides a list filtered by the producer kind |
| `check.` | `Port` uses variants that support the older dot notation, or `EdgeKind(names)` provides the filtered list |

A root key has an empty path. A nested path such as `jobs[0].approval.reviewers[1]` uses the host's serialized field names. Look up those fields in your schema to offer descriptions, enum choices and other typed suggestions. A `with` block belongs to the enclosing element. The editor can omit `excluded` keys without maintaining its own list of reserved words.

If a source has not yet been declared, completion can offer all otherwise eligible names. The reader checks endpoints once it has the complete graph.

This helper uses the same parser as a full read. It never runs the host deserializer or graph checks. It offers no suggestions inside comments or strings and stops at an earlier syntax error. Its result describes a position in the grammar. A complete document still needs to pass `graaf::from_str`.

### Completing a connection

In the [code index](../examples/codebase/codebase.graaf), a file can declare a symbol.
After `src -contains-> lib-rs -declares { line: 12 }-> pa`, the parser offers
`parse` and `verify`. The editor can filter these to `parse` using the prefix `pa`.
The first arrow's restrictions stop at `lib-rs`.

Try it in Neovim from the repository root. This [small example](../examples/codebase/complete.lua)
asks the Rust reader for destinations, fields and string choices using the text up to your cursor.

```sh
cargo build --locked --example codebase
nvim -u NONE -i NONE -n examples/codebase/codebase.graaf -c 'luafile examples/codebase/complete.lua'
```

Remove `parse` after the first `-declares` arrow. In insert mode, press
`Ctrl-X Ctrl-U` after the space to see both symbols. Cancel with `Ctrl-E`,
type `pa` and repeat. Only `parse` remains. Run
`nvim --headless -u NONE -i NONE -n -l scripts/check-completion.lua` to
[replay the edits](../scripts/check-completion.lua) in a scratch buffer. The same test fills in `line`, chooses `"call"` and completes the remaining `site_count` field.

Plain arrows use the schema's default edge kind when present. A known source
of the wrong kind gives an empty list. A forward reference leaves the source
kind open. Suggestions check endpoint kinds only. A complete graph can still
fail a rule such as acyclicity. Rust consumers matching every `Expected`
variant should handle `EdgeTarget` alongside `EdgeKind`.

## One positional field

A record node can put one field in parentheses. For example,
`build: Container("rust") { command: "test" }` supplies the same data as
`build: Container { image: "rust", command: "test" }`. The formatter omits
an empty trailing record. Requirements and `with` still belong to the node.

Mark the field with `#[graaf(positional)]` inside a named variant. For a
separate struct, derive `graaf::Record` on it, mark its field the same way
and declare the variant as `Query(#[graaf(record)] Sql)`. Serde checks the
value type. Supplying the field twice, even via an alias, is an error.
