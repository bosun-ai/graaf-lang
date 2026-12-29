# Graaf for Python

Catch a missing node or a path that skips review before running a graph. The wheel
includes the same Rust reader and graph checks as the Rust crate.

```python
import graaf_lang as graaf

graph = graaf.loads("Dag { entry: a a: Node b: Node a -> b }", schema="Dag")
assert graph["edges"][0]["to"] == "b"
print(graaf.dumps(graph, schema="Dag"))
```

See the [binding guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md)
for graph types, requirements, error paths and local builds. Distributed under MIT.

Select `Multigraph` for structural links with no entry. Parallel edges keep their own labels and metadata. The execution schemas `Graph` and `Dag` also accept `requires [a.pass, b.fail]`. See the [schema and diagnostics guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md).
