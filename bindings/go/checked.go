package graaf

import (
	"context"
	"encoding/json"
	"fmt"
	"iter"
	"maps"
	"os"
	"slices"
	"strings"
)

// Checked owns a Rust-checked graph and its original schema and document name.
type Checked struct {
	engine  *Engine
	graph   Graph
	options Options
}

// FromStr reads a checked graph under the selected schema.
func (e *Engine) FromStr(ctx context.Context, source string, options Options) (*Checked, error) {
	graph, err := e.parse(ctx, source, options)
	if err != nil {
		return nil, err
	}
	return &Checked{e, graph, options.defaults()}, nil
}

// FromStrAt names the document for all diagnostics without opening a file.
func (e *Engine) FromStrAt(ctx context.Context, document, source string, options Options) (*Checked, error) {
	options.Document = document
	return e.FromStr(ctx, source, options)
}

// FromFile reads a UTF-8 document without translating line endings.
func (e *Engine) FromFile(ctx context.Context, path string, options Options) (*Checked, error) {
	if err := ctx.Err(); err != nil {
		return nil, fmt.Errorf("%s: $: %w", path, err)
	}
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("%s: $: %w", path, err)
	}
	return e.FromStrAt(ctx, path, string(data), options)
}

// NewChecked runs reference, schema and policy checks on an edited graph.
func (e *Engine) NewChecked(ctx context.Context, graph Graph, options Options) (*Checked, error) {
	checked, err := e.check(ctx, graph, options)
	if err != nil {
		return nil, err
	}
	return &Checked{e, checked, options.defaults()}, nil
}

// Graph returns an independent copy including every label and JSON payload.
func (c *Checked) Graph() Graph {
	g := c.graph
	g.Meta = cloneMeta(g.Meta)
	g.Nodes = slices.Clone(g.Nodes)
	for i, n := range g.Nodes {
		g.Nodes[i].Kind.Data = slices.Clone(n.Kind.Data)
		g.Nodes[i].Requires = slices.Clone(n.Requires)
		g.Nodes[i].Label = cloneLabel(n.Label)
		g.Nodes[i].Meta = cloneMeta(n.Meta)
	}
	g.Edges = slices.Clone(g.Edges)
	for i, edge := range g.Edges {
		g.Edges[i] = edge.clone()
	}
	return g
}

func cloneLabel(label *string) *string {
	if label == nil {
		return nil
	}
	s := *label
	return &s
}

func cloneMeta(meta map[string]json.RawMessage) map[string]json.RawMessage {
	values := maps.Clone(meta)
	for k, data := range meta {
		values[k] = slices.Clone(data)
	}
	return values
}

func (e Edge) clone() Edge {
	e.Label = cloneLabel(e.Label)
	e.Meta = cloneMeta(e.Meta)
	return e
}

// Analysis creates a view over every arrow of the graph.
func (c *Checked) Analysis() Analysis {
	if c == nil {
		return Analysis{}
	}
	return Analysis{engine: c.engine, input: request{Options: c.options, Graph: &c.graph}, edges: c.graph.Edges}
}

func (c *Checked) checkRead(ctx context.Context) error {
	if c == nil || c.engine == nil {
		return &Error{Document: "<memory>", Path: "graph", Message: "use a checked graph"}
	}
	if err := ctx.Err(); err != nil {
		return fmt.Errorf("%s: $: %w", c.options.Document, err)
	}
	return nil
}

// NodeAt returns an independent ID from this snapshot, or nil past the last node.
func (c *Checked) NodeAt(ctx context.Context, index int) (*string, error) {
	if err := c.checkRead(ctx); err != nil {
		return nil, err
	}
	if !validPosition(index) {
		return nil, &Error{Document: c.options.Document, Path: "index", Message: "expected a non-negative position that fits the reader"}
	}
	if index >= len(c.graph.Nodes) {
		return nil, nil
	}
	id := c.graph.Nodes[index].ID
	return &id, nil
}

// NodeIndices iterates node positions in declaration order.
func (c *Checked) NodeIndices() iter.Seq[int] {
	return func(yield func(int) bool) {
		for i := range c.graph.Nodes {
			if !yield(i) {
				return
			}
		}
	}
}

// EdgeIndices iterates arrow positions in declaration order.
func (c *Checked) EdgeIndices() iter.Seq[int] {
	return func(yield func(int) bool) {
		for i := range c.graph.Edges {
			if !yield(i) {
				return
			}
		}
	}
}

// Outgoing pairs each target position with the corresponding arrow.
func (c *Checked) Outgoing(ctx context.Context, source int) (iter.Seq2[int, Edge], error) {
	links, err := c.LinksFrom(ctx, source)
	if err != nil {
		return nil, err
	}
	return func(yield func(int, Edge) bool) {
		for _, link := range links {
			if !yield(link.Node, c.graph.Edges[link.Edge].clone()) {
				return
			}
		}
	}, nil
}

// Verify checks the discovery tree against a graph and starting ID.
func (tree Reachability) Verify(ctx context.Context, c *Checked, root string) (bool, error) {
	tree.TreeEdges = list(tree.TreeEdges)
	return c.engine.verifyReachability(ctx, c.graph, root, tree, c.options)
}

// RequirementFromStr checks a node.outcome reference.
func (e *Engine) RequirementFromStr(ctx context.Context, source string, options Options) (Requirement, error) {
	reference := Requirement(source)
	if _, err := e.requirementParts(ctx, reference, options); err != nil {
		return "", err
	}
	return reference, nil
}

// Node returns the producer ID.
func (r Requirement) Node() string { node, _, _ := strings.Cut(string(r), "."); return node }

// Port returns the required outcome.
func (r Requirement) Port() string { _, port, _ := strings.Cut(string(r), "."); return port }
