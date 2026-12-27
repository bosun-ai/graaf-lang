# Graaf for TypeScript

Catch missing edges and unsafe paths before running a graph. This ESM package
includes the Rust reader compiled to WebAssembly, with types for the shipped
graph schemas. Importing it loads the module once.

```ts
import { parse, format } from "graaf-lang";

const options = { schema: "Dag" } as const;
const graph = parse("Dag { entry: a a: Node b: Node a -> b }", options);
console.log(format(graph, options));
```

Use Node 22 or a browser with ES modules, WebAssembly and top-level await.
Serve the adjacent `.wasm` file with the JavaScript in browser builds.

See the [binding guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md).
Distributed under MIT.

Select `Multigraph` for structural links with no entry. Parallel edges keep their own labels and metadata. The execution schemas `Graph` and `Dag` also accept `requires [a.pass, b.fail]`. See the [schema and diagnostics guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md).
