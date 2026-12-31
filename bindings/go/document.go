package graaf

import (
	"context"
	"encoding/json"
	"fmt"
	"maps"
	"slices"
)

// SourceMap links field paths to UTF-8 byte ranges with exclusive ends.
type SourceMap map[string]Span

// Document owns source, graph and ranges for one checked revision.
type Document struct {
	source                    string
	checked                   *Checked
	locations                 SourceMap
	body                      Span
	arrows, comments, strings []Span
	statements                []int
}

// ParseDocument checks the source and keeps the document name on every error.
func (e *Engine) ParseDocument(ctx context.Context, document, source string, options Options) (*Document, error) {
	options.Document = document
	located, err := e.parseWithSpans(ctx, source, options)
	if err != nil {
		return nil, err
	}
	return located.document(e, options, source), nil
}

func (l locatedGraph) document(engine *Engine, options Options, source string) *Document {
	return &Document{
		source: source, checked: &Checked{engine, l.Graph, options.defaults()},
		locations: l.Locations, body: l.Body, arrows: l.Arrows, comments: l.Comments,
		statements: l.Statements, strings: l.Strings,
	}
}

// FromStrWithSpans returns a checked graph with its original byte ranges.
func (e *Engine) FromStrWithSpans(ctx context.Context, source string, options Options) (*Checked, SourceMap, error) {
	doc, err := e.ParseDocument(ctx, options.Document, source, options)
	if err != nil {
		return nil, nil, err
	}
	return doc.checked, doc.locations, nil
}

// Source returns the exact text that was parsed.
func (d *Document) Source() string { return d.source }

// Checked returns the graph that belongs to this revision.
func (d *Document) Checked() *Checked { return d.checked }

// Locations maps field paths to byte ranges in Source.
func (d *Document) Locations() SourceMap { return maps.Clone(d.locations) }

// IntoParts returns the source, checked graph and locations together.
func (d *Document) IntoParts() (string, *Checked, SourceMap) {
	return d.source, d.checked, d.Locations()
}

// HasComments reports whether a rewrite would discard comments.
func (d *Document) HasComments() bool { return len(d.comments) > 0 }

// Syntax returns a copy of the token ranges for this revision.
func (d *Document) Syntax() Syntax {
	return Syntax{
		Body: d.body, Arrows: slices.Clone(d.arrows), Comments: slices.Clone(d.comments),
		Statements: slices.Clone(d.statements), Strings: slices.Clone(d.strings), doc: d,
	}
}

// EdgeSpans locates a path's arrows in visit order.
func (d *Document) EdgeSpans(ctx context.Context, edges []int) ([]Span, error) {
	if err := d.checked.checkRead(ctx); err != nil {
		return nil, err
	}
	spans := make([]Span, len(edges))
	for pos, index := range edges {
		if !validPosition(index) {
			return nil, d.edgeError(pos, "expected a non-negative position that fits the reader")
		}
		key := fmt.Sprintf("edges[%d]", index)
		span, ok := d.locations[key]
		if !ok {
			return nil, d.edgeError(index, "missing edge location")
		}
		spans[pos] = span
	}
	return spans, nil
}

// Occurrence identifies one arrow within its original document.
type Occurrence struct {
	revision *Document
	index    int
}

// Edge identifies one arrow, even between parallel edges.
func (d *Document) Edge(index int) (Occurrence, error) {
	if !validPosition(index) || index >= len(d.checked.graph.Edges) {
		return Occurrence{}, d.edgeError(index, "unknown edge position")
	}
	return Occurrence{d, index}, nil
}

func (d *Document) edgeError(index int, message string) error {
	return &Error{Document: d.checked.options.Document, Path: fmt.Sprintf("edges[%d]", index), Message: message}
}

// Preview is a checked candidate. A rewrite may discard comments.
type Preview struct{ value preview }

// Source returns the proposed source text.
func (p Preview) Source() string { return p.value.Source }

// IsRewrite reports whether the entire document was reformatted.
func (p Preview) IsRewrite() bool { return p.value.IsRewrite }

// Format returns a checked document with fresh positions and the original comments.
func (d *Document) Format(ctx context.Context) (*Document, error) {
	c := d.checked
	next, err := c.engine.formatDocument(ctx, d.source, c.options)
	if err != nil {
		return nil, err
	}
	return next.Located.document(c.engine, c.options, next.Source), nil
}

// Preview inspects a replacement graph without modifying this revision.
func (d *Document) Preview(ctx context.Context, target Graph) (Preview, error) {
	value, err := d.checked.engine.preview(ctx, d.source, target, d.checked.options)
	return Preview{value}, err
}

// Edit collects changes to one document. Apply checks them together.
type Edit struct {
	doc     *Document
	changes []json.RawMessage
}

// Edit starts a batch against the original text.
func (d *Document) Edit() *Edit { return &Edit{doc: d} }

func (e *Edit) check(arrow Occurrence) error {
	if e.doc != arrow.revision {
		return e.doc.edgeError(arrow.index, "arrow belongs to another revision")
	}
	return nil
}

func (e *Edit) push(change map[string]any) error {
	data, err := json.Marshal(change)
	if err != nil {
		return fmt.Errorf("%s: edits[%d]: %w", e.doc.checked.options.Document, len(e.changes), err)
	}
	e.changes = append(e.changes, data)
	return nil
}

// Apply returns a new checked revision. A failed edit leaves the input intact.
func (e *Edit) Apply(ctx context.Context) (*Document, error) {
	c := e.doc.checked
	next, err := call[revisionGraph](ctx, c.engine, request{
		Options: c.options, Op: "apply", Source: &e.doc.source, Args: map[string]any{"edits": list(e.changes)},
	})
	if err != nil {
		return nil, err
	}
	return next.Located.document(c.engine, c.options, next.Source), nil
}
