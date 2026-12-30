package graaf

import (
	"context"
	"fmt"
	"slices"
)

// Analysis queries a graph checked by a registered type.
type Analysis = View[Edge]

// View queries a checked graph. Selections retain original arrow indices.
type View[E interface{ clone() E }] struct {
	engine    *Engine
	input     request
	edges     []E
	selection []int
	err       error
}

// Analysis checks source against this schema before opening a query view.
func (s *Schema) Analysis(ctx context.Context, document, source string) (View[EdgeInstance], error) {
	graph, err := s.Parse(ctx, document, source)
	if err != nil {
		return View[EdgeInstance]{}, err
	}
	input := request{Options: Options{Document: document}, Source: &source,
		schemaFile: true, Args: map[string]any{"definition": s.definition}}
	return View[EdgeInstance]{engine: s.engine, input: input, edges: graph.Edges}, nil
}

func (e EdgeInstance) clone() EdgeInstance {
	e.Payload = slices.Clone(e.Payload)
	return e
}

// Select narrows the view to the listed arrows. Nil leaves the view unchanged.
// An empty slice keeps no arrows. Queries report any unknown positions.
func (v View[E]) Select(indices []int) View[E] {
	if indices == nil || v.err != nil || v.engine == nil {
		return v
	}
	keep := make(map[int]bool, len(indices))
	for pos, i := range indices {
		if i < 0 || i >= len(v.edges) {
			v.err = &Error{Document: v.input.Document, Path: fmt.Sprintf("selection[%d]", pos), Message: "unknown edge position"}
			return v
		}
		keep[i] = true
	}
	selected := make([]int, 0, len(keep))
	if v.selection == nil {
		for i := range keep {
			selected = append(selected, i)
		}
		slices.Sort(selected)
	} else {
		for _, i := range v.selection {
			if keep[i] {
				selected = append(selected, i)
			}
		}
	}
	v.selection = selected
	return v
}

// SelectFunc keeps only arrows accepted by the predicate.
func (v View[E]) SelectFunc(keep func(E) bool) View[E] {
	if v.err != nil || v.engine == nil {
		return v
	}
	selected := []int{}
	count := len(v.edges)
	if v.selection != nil {
		count = len(v.selection)
	}
	for i := range count {
		index := i
		if v.selection != nil {
			index = v.selection[i]
		}
		if keep(v.edges[index].clone()) {
			selected = append(selected, index)
		}
	}
	v.selection = selected
	return v
}

func query[T any, E interface{ clone() E }](ctx context.Context, v View[E], op string, args map[string]any) (T, error) {
	var zero T
	if v.err != nil {
		return zero, v.err
	}
	if v.engine == nil {
		return zero, &Error{Document: "<memory>", Path: "graph", Message: "use a checked graph"}
	}
	args["selection"] = v.selection
	input := v.input
	if input.schemaFile {
		args["definition"] = input.Args["definition"]
		args["query"] = op
		op = "schema_analysis"
	}
	input.Op, input.Args = op, args
	return call[T](ctx, v.engine, input)
}

// EdgeSpans locates each arrow in the original document, in traversal order.
func (p Path) EdgeSpans(ctx context.Context, doc *Document) ([]Span, error) {
	return doc.EdgeSpans(ctx, p.Edges)
}
