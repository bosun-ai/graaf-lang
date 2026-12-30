# Tree-sitter for Graaf

Highlight a graph as you type, even if a statement is incomplete. The grammar
identifies node declarations, edge payloads, outcomes and data fields. Their
meaning comes from your Rust schema.

With Node.js, npm, a C compiler and a POSIX shell, run these commands here.

```sh
npm ci
npm test
npm run build
npx tree-sitter highlight ../../examples/codebase/codebase.graaf
```

The build produces a native parser in `codegen/graaf.so`. For another platform
or editor, choose an output path with `npx tree-sitter build codegen -o PATH`
after `npm run generate`. The exported language function is `tree_sitter_graaf`.
Use the `graaf` language ID for `.graaf` files and Markdown fences. Install the
query files from [queries](queries) for highlighting, folds, indentation and
text objects as supported by your editor.

Edit `grammar.js`, `scanner.c` or the queries. The scanner reads a whole
multiline string as one token so an arrow inside a script stays text. Its
delimiter rules follow [the Rust reader](../../crates/graaf-format/src/block.rs).
Generated C and metadata live under `codegen/` and are rebuilt from source.

The tests cover syntax trees, highlights, incremental edits and all checked-in
examples and package fixtures. Add a corpus case when changing the language.
For graph rules and diagnostics, [read the document with Graaf](../../docs/format.md).
