package graaf

import (
	"context"
	"fmt"
	"io"
)

// Formatter prints fragments and reads token positions.
type Formatter struct{ engine *Engine }

// Format returns the formatting operations for this engine.
func (e *Engine) Format() Formatter { return Formatter{e} }

// Segments prints paths built with Key and Index.
type Segments struct{ engine *Engine }

// Segment returns path operations for this engine.
func (e *Engine) Segment() Segments { return Segments{e} }

// WithSyntax reads the graph, field ranges and syntax together.
func (f Formatter) WithSyntax(ctx context.Context, source string, options Options) (*Checked, SourceMap, Syntax, error) {
	d, err := f.engine.ParseDocument(ctx, options.Document, source, options)
	if err != nil {
		return nil, nil, Syntax{}, err
	}
	return d.checked, d.Locations(), d.Syntax(), nil
}

// Syntax groups UTF-8 byte ranges from one checked revision.
type Syntax struct {
	Body       Span
	Arrows     []Span
	Comments   []Span
	Statements []int
	Strings    []Span
	doc        *Document
}

func (s Syntax) at(ctx context.Context, index int) (token, error) {
	c := s.doc.checked
	return c.engine.syntaxAt(ctx, s.doc.source, index, c.options)
}

// KeyFor locates the key of a value starting at this byte.
func (s Syntax) KeyFor(ctx context.Context, index int) (*Span, error) {
	value, err := s.at(ctx, index)
	return value.Key, err
}

// GroupKey locates the name of the group opening at this byte.
func (s Syntax) GroupKey(ctx context.Context, index int) (*Span, error) {
	value, err := s.at(ctx, index)
	return value.GroupKey, err
}

// Declaration identifies a compact field declaration starting here.
func (s Syntax) Declaration(ctx context.Context, index int) (*Declaration, error) {
	value, err := s.at(ctx, index)
	return value.Declaration, err
}

// ToWriter checks the complete graph before writing any UTF-8 bytes.
func (e *Engine) ToWriter(ctx context.Context, writer io.Writer, graph Graph, options Options) error {
	source, err := e.ToString(ctx, graph, options)
	if err != nil {
		return err
	}
	n, err := io.WriteString(writer, source)
	if err == nil && n != len(source) {
		err = io.ErrShortWrite
	}
	if err != nil {
		return fmt.Errorf("%s: $: write graph: %w", options.defaults().Document, err)
	}
	return nil
}

// Push returns a new path with this literal key or index appended.
func (s Segment) Push(ctx context.Context, e *Engine, path string, options Options) (string, error) {
	return e.push(ctx, s, path, options)
}

// Ends checks that this segment is the last component of the path.
func (s Segment) Ends(ctx context.Context, e *Engine, path string, options Options) (bool, error) {
	return e.ends(ctx, s, path, options)
}
