package graaf

import (
	"context"
	"fmt"
	"slices"
)

// Analysis queries a checked graph. Selections retain original arrow indices.
type Analysis struct {
	checked   *Checked
	selection []int
	err       error
}

// Select narrows the view to the listed arrows. Nil leaves the view unchanged.
// An empty slice keeps no arrows. Queries report any unknown positions.
func (v Analysis) Select(indices []int) Analysis {
	if indices == nil || v.err != nil || v.checked == nil {
		return v
	}
	keep := make(map[int]bool, len(indices))
	for pos, i := range indices {
		if i < 0 || i >= len(v.checked.graph.Edges) {
			v.err = &Error{Document: v.checked.options.Document, Path: fmt.Sprintf("selection[%d]", pos), Message: "unknown edge position"}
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
func (v Analysis) SelectFunc(keep func(Edge) bool) Analysis {
	if v.err != nil || v.checked == nil {
		return v
	}
	indices := v.checked.EdgeIndices()
	if v.selection != nil {
		indices = slices.Values(v.selection)
	}
	selected := []int{}
	for i := range indices {
		if keep(v.checked.graph.Edges[i].clone()) {
			selected = append(selected, i)
		}
	}
	v.selection = selected
	return v
}

func query[T any](ctx context.Context, v Analysis, op string, args map[string]any) (T, error) {
	var zero T
	if v.err != nil {
		return zero, v.err
	}
	if v.checked == nil {
		return zero, &Error{Document: "<memory>", Path: "graph", Message: "use a checked graph"}
	}
	args["selection"] = v.selection
	c := v.checked
	return call[T](ctx, c.engine, request{Op: op, Options: c.options, Graph: &c.graph, Args: args})
}

// EdgeSpans locates each arrow in the original document, in traversal order.
func (p Path) EdgeSpans(ctx context.Context, doc *Document) ([]Span, error) {
	return doc.EdgeSpans(ctx, p.Edges)
}
