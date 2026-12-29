# Graaf for Go

Parse checked graphs with a typed Go API. The release tag includes the Rust reader
as a WebAssembly module. There is no cgo dependency.

```go
package main

import (
    "context"
    "fmt"
    "log"

    "github.com/bosun-ai/graaf-lang/bindings/go"
)

func main() {
    ctx := context.Background()
    engine, err := graaf.New(ctx)
    if err != nil { log.Fatal(err) }
    defer engine.Close(ctx)

    opts := graaf.Options{Schema: "Dag", Document: "example.graaf"}
    graph, err := engine.Parse(ctx, "Dag { entry: a a: Node b: Node a -> b }", opts)
    if err != nil { log.Fatal(err) }
    fmt.Println(graph.Edges[0].To)
}
```

For a checkout, install the `wasm32-wasip1` target with Rustup, then run
`go generate ./...` and `go test -race ./...` in this directory.

See the [binding guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md).
Distributed under MIT.

Select `Multigraph` for structural links with no entry. Parallel edges keep their own labels and metadata. The execution schemas `Graph` and `Dag` also accept `requires [a.pass, b.fail]`. See the [schema and diagnostics guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md).
