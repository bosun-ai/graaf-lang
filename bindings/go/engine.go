// Package graaf reads and checks graphs written in plain text.
// A graph connects nodes, such as steps in a workflow, with arrows called edges.
// Use a checkpoint claim to find a path that skips a required step.
//
// Reuse an Engine across requests. Its methods may run concurrently.
//
// Graaf is by [Timon Vonk] and [Bosun.ai].
//
// [Timon Vonk]: https://github.com/timonv
// [Bosun.ai]: https://github.com/bosun-ai
package graaf

import (
	"bytes"
	"context"
	_ "embed"
	"encoding/json"
	"fmt"
	"math"
	"unicode/utf8"

	"github.com/tetratelabs/wazero"
	"github.com/tetratelabs/wazero/imports/wasi_snapshot_preview1"
)

//go:generate sh ../build-wasi.sh go
//go:embed graaf.wasm
var reader []byte

// Engine shares compiled code. Each call gets its own memory and input streams.
type Engine struct {
	runtime wazero.Runtime
	module  wazero.CompiledModule
}

// New compiles the embedded parser. Close the engine when finished with it.
func New(ctx context.Context) (*Engine, error) {
	runtime := wazero.NewRuntimeWithConfig(ctx, wazero.NewRuntimeConfig().WithCloseOnContextDone(true))
	if _, err := wasi_snapshot_preview1.Instantiate(ctx, runtime); err != nil {
		runtime.Close(ctx)
		return nil, fmt.Errorf("graaf.wasm: $: initialize WASI: %w", err)
	}
	module, err := runtime.CompileModule(ctx, reader)
	if err != nil {
		runtime.Close(ctx)
		return nil, fmt.Errorf("graaf.wasm: $: compile reader: %w", err)
	}
	return &Engine{runtime, module}, nil
}

// Close releases compiled code and any active instances.
func (e *Engine) Close(ctx context.Context) error {
	if e == nil || e.runtime == nil {
		return nil
	}
	if err := e.runtime.Close(ctx); err != nil {
		return fmt.Errorf("graaf.wasm: $: close engine: %w", err)
	}
	return nil
}

// Options selects a host type and the source path for diagnostics.
// The zero value selects Graph and <memory>. No path is opened by the reader.
type Options struct {
	Schema   SchemaName `json:"schema,omitempty"`
	Document string     `json:"document"`
}

type request struct {
	Options
	schemaFile bool
	Op         string         `json:"op"`
	Source     *string        `json:"source,omitempty"`
	Graph      *Graph         `json:"graph,omitempty"`
	Args       map[string]any `json:"args,omitempty"`
}

// A nil Go slice represents an empty collection in Graaf. JSON would encode it as null.
func list[T any](items []T) []T {
	if items == nil {
		return []T{}
	}
	return items
}

func normalize(graph Graph) Graph {
	graph.Nodes = list(graph.Nodes)
	graph.Edges = list(graph.Edges)
	return graph
}

func (o Options) defaults() Options {
	if o.Document == "" {
		o.Document = "<memory>"
	}
	if o.Schema == "" {
		o.Schema = SchemaNameGraph
	}
	return o
}

// Match the positions accepted by the wasm32 reader.
func validPosition(index int) bool {
	return index >= 0 && uint64(index) <= math.MaxUint32
}

// encoding/json silently replaces invalid bytes, shifting source spans.
func checkUTF8(document, source string) error {
	for i, r := range source {
		if r != utf8.RuneError {
			continue
		}
		if _, size := utf8.DecodeRuneInString(source[i:]); size == 1 {
			name := Options{Document: document}.defaults().Document
			return &Error{Document: name, Path: "$", Message: "invalid UTF-8", Span: &Span{i, i + 1}}
		}
	}
	return nil
}

func call[T any](ctx context.Context, e *Engine, req request) (T, error) {
	var zero T
	req.Options = req.Options.defaults()
	if req.schemaFile {
		req.Schema = ""
	}
	if err := ctx.Err(); err != nil {
		return zero, fmt.Errorf("%s: $: %w", req.Document, err)
	}
	if e == nil || e.runtime == nil {
		return zero, &Error{Document: req.Document, Path: "$", Message: "use an engine created with graaf.New"}
	}
	if req.Graph != nil {
		graph := normalize(*req.Graph)
		req.Graph = &graph
	}
	if req.Source != nil {
		if err := checkUTF8(req.Document, *req.Source); err != nil {
			return zero, err
		}
	}
	input, err := json.Marshal(req)
	if err != nil {
		return zero, fmt.Errorf("%s: $: encode graph: %w", req.Document, err)
	}
	var output bytes.Buffer
	cfg := wazero.NewModuleConfig().WithName("").WithStdin(bytes.NewReader(input)).WithStdout(&output)
	instance, err := e.runtime.InstantiateModule(ctx, e.module, cfg)
	if err != nil {
		if ctx.Err() != nil {
			err = ctx.Err()
		}
		return zero, fmt.Errorf("%s: $: run reader: %w", req.Document, err)
	}
	if err := instance.Close(ctx); err != nil {
		return zero, fmt.Errorf("%s: $: close reader: %w", req.Document, err)
	}
	var reply struct {
		OK    T      `json:"ok"`
		Error *Error `json:"error"`
	}
	if err := json.Unmarshal(output.Bytes(), &reply); err != nil {
		return zero, fmt.Errorf("%s: $: decode reply: %w", req.Document, err)
	}
	if reply.Error != nil {
		return zero, reply.Error
	}
	return reply.OK, nil
}
