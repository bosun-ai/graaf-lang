package graaf

import (
	"context"
	"encoding/json"
)

// Schemars exports the selected JSON Schema, including Graaf rules.
type Schemars struct{ engine *Engine }

// Schemars returns the schema export operations.
func (e *Engine) Schemars() Schemars { return Schemars{e} }

// Vocabulary reads schema files and inspects Graaf identifiers.
type Vocabulary struct{ engine *Engine }

// Schema returns the schema helpers for this engine.
func (e *Engine) Schema() Vocabulary { return Vocabulary{e} }

type schemaOrigin struct {
	engine  *Engine
	options Options
	field   string
}

// SchemaFor looks up a registered graph type, including field names and rules.
func (e *Engine) SchemaFor(ctx context.Context, name SchemaName) (SchemaInfo, error) {
	schema, err := e.schema(ctx, name)
	if err != nil {
		return SchemaInfo{}, err
	}
	origin := schemaOrigin{engine: e, options: Options{Schema: schema.Name}}
	schema.origin = origin
	schema.Fields.origin = origin
	for name, value := range schema.Fields.Declarations {
		value.origin = origin
		value.origin.field = name
		schema.Fields.Declarations[name] = value
	}
	for i := range schema.Ports {
		schema.Ports[i].origin = origin
	}
	return schema, nil
}

// SuggestEdges lists arrows allowed for the endpoint kinds known so far.
func (s SchemaInfo) SuggestEdges(ctx context.Context, sourceKind, targetKind *string) ([]EdgeVariant, error) {
	ports, err := s.origin.engine.suggestEdges(ctx, sourceKind, targetKind, s.origin.options)
	for i := range ports {
		ports[i].origin = s.origin
	}
	return ports, err
}

// FieldSet keeps compact declarations and their aliases together.
type FieldSet struct {
	Declarations map[string]Declaration
	origin       schemaOrigin
}

// UnmarshalJSON reads declaration records keyed by their field names.
func (f *FieldSet) UnmarshalJSON(data []byte) error { return json.Unmarshal(data, &f.Declarations) }

// MarshalJSON writes just the field declarations.
func (f FieldSet) MarshalJSON() ([]byte, error) { return json.Marshal(f.Declarations) }

// Resolve looks up a compact declaration by input field or alias.
func (f FieldSet) Resolve(ctx context.Context, field string) (*DeclaredMap, error) {
	value, err := f.origin.engine.resolveField(ctx, field, f.origin.options)
	if value != nil {
		value.Declaration.origin = f.origin
		value.Declaration.origin.field = field
	}
	return value, err
}

// IsReserved reports whether metadata would overwrite a declared member.
func (d Declaration) IsReserved(ctx context.Context, key string) (bool, error) {
	return d.origin.engine.isReserved(ctx, d.origin.field, key, d.origin.options)
}

// SupportsDot reports whether this arrow can use the source.kind spelling.
func (p EdgeVariant) SupportsDot(ctx context.Context) (bool, error) {
	return p.origin.engine.supportsDot(ctx, p.Name, p.origin.options)
}

// Check checks whether this arrow may connect the given node kinds.
func (p EdgeVariant) Check(ctx context.Context, sourceKind, targetKind string) error {
	_, err := p.origin.engine.checkEndpoints(ctx, p.Name, sourceKind, targetKind, p.origin.options)
	return err
}

// AcceptsSource reports whether this arrow may leave a node of the given kind.
func (p EdgeVariant) AcceptsSource(ctx context.Context, kind string) (bool, error) {
	return p.origin.engine.acceptsSource(ctx, p.Name, kind, p.origin.options)
}

// AcceptsTarget reports whether this arrow may enter a node of the given kind.
func (p EdgeVariant) AcceptsTarget(ctx context.Context, kind string) (bool, error) {
	return p.origin.engine.acceptsTarget(ctx, p.Name, kind, p.origin.options)
}
