// Package graaf checks graph documents with Graaf's embedded Rust reader.
// Reuse an Engine across requests. Its methods may run concurrently.
package graaf

import (
	"bytes"
	"context"
	_ "embed"
	"encoding/json"
	"fmt"
	"unicode/utf8"

	"github.com/tetratelabs/wazero"
	"github.com/tetratelabs/wazero/imports/wasi_snapshot_preview1"
)

//go:generate sh build.sh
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
	if err := e.runtime.Close(ctx); err != nil {
		return fmt.Errorf("graaf.wasm: $: close engine: %w", err)
	}
	return nil
}

// Options selects a host type and the source path for diagnostics.
// The zero value selects Graph and <memory>. No path is opened by the reader.
type Options struct {
	Schema   string `json:"schema"`
	Document string `json:"document"`
}

type request struct {
	Options
	Op     string `json:"op"`
	Source string `json:"source"`
	Graph  *Graph `json:"graph,omitempty"`
}

// Parse returns a graph only if it satisfies the selected host rules.
func (e *Engine) Parse(ctx context.Context, source string, options Options) (Graph, error) {
	return call[Graph](ctx, e, request{Options: options, Op: "parse", Source: source})
}

// Format rechecks edits before returning a document.
func (e *Engine) Format(ctx context.Context, graph Graph, options Options) (string, error) {
	if graph.Edges == nil {
		graph.Edges = []Edge{}
	}
	return call[string](ctx, e, request{Options: options, Op: "format", Graph: &graph})
}

// Schema returns a registered type's vocabulary and structural rules.
func (e *Engine) Schema(ctx context.Context, name string) (Schema, error) {
	return call[Schema](ctx, e, request{Options: Options{Schema: name}, Op: "schema"})
}

// Schemas lists the names compiled into this package.
func (e *Engine) Schemas(ctx context.Context) ([]string, error) {
	return call[[]string](ctx, e, request{Op: "schemas"})
}

// Expected describes the identifier at the end of prefix, or returns nil.
func (e *Engine) Expected(ctx context.Context, prefix string, options Options) (*Hint, error) {
	return call[*Hint](ctx, e, request{Options: options, Op: "expected", Source: prefix})
}

func call[T any](ctx context.Context, e *Engine, req request) (T, error) {
	var zero T
	if req.Document == "" {
		req.Document = "<memory>"
	}
	if req.Schema == "" {
		req.Schema = "Graph"
	}
	if err := ctx.Err(); err != nil {
		return zero, fmt.Errorf("%s: $: %w", req.Document, err)
	}
	// encoding/json silently replaces invalid bytes, shifting source spans.
	for i, r := range req.Source {
		if r != utf8.RuneError {
			continue
		}
		if _, size := utf8.DecodeRuneInString(req.Source[i:]); size == 1 {
			return zero, &Error{Document: req.Document, Path: "$", Message: "invalid UTF-8", Span: &Span{i, i + 1}}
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
