package graaf

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"maps"
	"os"
	"slices"
)

// Runtime reads project schemas without registering new host types.
type Runtime struct{ engine *Engine }

// Runtime returns the runtime schema reader for this engine.
func (e *Engine) Runtime() Runtime { return Runtime{e} }

// RuntimeSchema keeps a checked definition. Multiple documents may use the same schema.
type RuntimeSchema struct {
	engine     *Engine
	document   string
	definition SchemaDefinition
}

// Load reads and checks a UTF-8 Graaf schema file.
func (r Runtime) Load(ctx context.Context, path string) (*RuntimeSchema, error) {
	if err := ctx.Err(); err != nil {
		return nil, fmt.Errorf("%s: $: %w", path, err)
	}
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("%s: $: %w", path, err)
	}
	return r.FromStrAt(ctx, path, string(data))
}

// FromStrAt checks a Schema document held in memory.
func (r Runtime) FromStrAt(ctx context.Context, document, source string) (*RuntimeSchema, error) {
	data, err := r.engine.runtimeFromStrAt(ctx, source, document)
	if err != nil {
		return nil, err
	}
	return &RuntimeSchema{r.engine, document, data}, nil
}

// FromJSONAt checks the JSON representation of a schema.
func (r Runtime) FromJSONAt(ctx context.Context, document, source string) (*RuntimeSchema, error) {
	data, err := r.engine.runtimeFromJsonAt(ctx, source, document)
	if err != nil {
		return nil, err
	}
	return &RuntimeSchema{r.engine, document, data}, nil
}

// FromDefinition checks a typed schema through the same Rust reader.
func (r Runtime) FromDefinition(ctx context.Context, document string, definition SchemaDefinition) (*RuntimeSchema, error) {
	definition.Kinds = list(definition.Kinds)
	definition.Relations = list(definition.Relations)
	data, err := json.Marshal(definition)
	if err != nil {
		return nil, fmt.Errorf("%s: $: %w", document, err)
	}
	return r.FromJSONAt(ctx, document, string(data))
}

// Name returns the graph name expected before the opening brace.
func (s *RuntimeSchema) Name() string { return s.definition.Name }

// Definition returns an independent copy suitable for editing or exchanging as JSON.
func (s *RuntimeSchema) Definition() SchemaDefinition {
	value := s.definition
	if value.Rules != nil {
		rules := *value.Rules
		value.Rules = &rules
	}
	value.Kinds = slices.Clone(value.Kinds)
	for i, kind := range value.Kinds {
		value.Kinds[i].Definition.Record = maps.Clone(kind.Definition.Record)
	}
	value.Relations = slices.Clone(value.Relations)
	for i, relation := range value.Relations {
		value.Relations[i].Fields = maps.Clone(relation.Fields)
	}
	return value
}

// Parse reads a checked graph with outgoing links indexed by node position.
func (s *RuntimeSchema) Parse(ctx context.Context, document, source string) (RuntimeGraph, error) {
	return s.engine.runtimeParse(ctx, s.definition, source, document)
}

// ParseWithSpans returns the graph and byte ranges of its fields in this source.
func (s *RuntimeSchema) ParseWithSpans(ctx context.Context, document, source string) (RuntimeRead, error) {
	return s.engine.runtimeParseWithSpans(ctx, s.definition, source, document)
}

// Expected suggests what can follow this incomplete document.
func (s *RuntimeSchema) Expected(ctx context.Context, prefix string) (*Expected, error) {
	return s.engine.runtimeExpected(ctx, s.definition, prefix, s.document)
}

// Format checks a graph and returns Graaf text.
func (s *RuntimeSchema) Format(ctx context.Context, document, source string) (string, error) {
	return s.engine.runtimeFormat(ctx, s.definition, source, document)
}

// ToString writes the schema itself as a Graaf document.
func (s *RuntimeSchema) ToString(ctx context.Context) (string, error) {
	return s.engine.runtimeToString(ctx, s.definition, s.document)
}

// NodeShape describes a scalar or record payload. The zero value means Unit.
type NodeShape struct {
	Node   Scalar
	Record map[string]Scalar
}

// MarshalJSON preserves empty records and the bare Unit spelling.
func (s NodeShape) MarshalJSON() ([]byte, error) {
	if s.Record == nil && s.Node == "" {
		return []byte(`"Unit"`), nil
	}
	return json.Marshal(struct {
		Node   Scalar            `json:"Node,omitempty"`
		Record map[string]Scalar `json:"Record,omitzero"`
	}{s.Node, s.Record})
}

// UnmarshalJSON reads the shape returned by the Rust schema reader.
func (s *NodeShape) UnmarshalJSON(input []byte) error {
	if bytes.Equal(input, []byte(`"Unit"`)) {
		*s = NodeShape{}
		return nil
	}
	type payload NodeShape
	var value payload
	if err := json.Unmarshal(input, &value); err != nil {
		return fmt.Errorf("definition: %w", err)
	}
	if (value.Node == "") == (value.Record == nil) {
		return fmt.Errorf("definition: expected Unit, Node or Record")
	}
	*s = NodeShape(value)
	return nil
}
