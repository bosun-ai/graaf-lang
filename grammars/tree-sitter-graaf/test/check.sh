#!/bin/sh
# Exercise the documents that Rust and all four language packages read.
set -eu
find ../../examples ../../bindings/fixtures -name '*.graaf' > codegen/examples
tree-sitter parse --quiet --stat --paths codegen/examples

for query in queries/*.scm; do
    tree-sitter query --quiet "$query" ../../examples/codebase/codebase.graaf
done

# Compare the entire tree, including byte ranges, after an incremental edit.
# A wider delimiter must keep the embedded triple quotes inside the string.
printf 'Plan {\r\n  a: Run(""""\r\n    draft\r\n    """")\r\n  a -> b\r\n}\r\n' > codegen/draft.graaf
sed 's/draft/print("""text""")/' codegen/draft.graaf > codegen/final.graaf
tree-sitter parse --edits '2,4 5 print("""text""")' -- codegen/draft.graaf > codegen/edited.tree
tree-sitter parse codegen/final.graaf > codegen/final.tree
diff -u codegen/final.tree codegen/edited.tree

# Removing the closing fence should keep everything through EOF in the string.
# Restoring it should bring back the same graph, including the following edge.
tree-sitter parse --edits '3,4 4 ' -- codegen/final.graaf > codegen/open.tree || test "$?" -eq 1
grep -Fq '(block_string [1, 9] - [6, 0])' codegen/open.tree
tree-sitter parse --edits '3,4 4 ' '3,4 0 """"' -- codegen/final.graaf > codegen/restored.tree
diff -u codegen/final.tree codegen/restored.tree
