package graaf_test

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"os"
	"reflect"
	"strings"
	"testing"

	"github.com/bosun-ai/graaf-lang/bindings/go"
)

func engineFor(t *testing.T) *graaf.Engine {
	t.Helper()
	engine, err := graaf.New(t.Context())
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := engine.Close(context.Background()); err != nil {
			t.Error(err)
		}
	})
	return engine
}

func fixture(t *testing.T, name string) []byte {
	t.Helper()
	contents, err := os.ReadFile("../fixtures/publish." + name)
	if err != nil {
		t.Fatal(err)
	}
	return contents
}

var options = graaf.Options{Schema: "Dag", Document: "graphs/release.graaf"}

func TestRoundTripThroughTheEmbeddedReader(t *testing.T) {
	engine := engineFor(t)
	ctx := t.Context()
	graph, err := engine.Parse(ctx, string(fixture(t, "graaf")), options)
	if err != nil {
		t.Fatal(err)
	}
	if graph.Nodes[1].ID != "publish" || graph.Nodes[1].Requires != "review.pass" {
		t.Fatal(graph)
	}
	var want graaf.Graph
	if err := json.Unmarshal(fixture(t, "json"), &want); err != nil {
		t.Fatal(err)
	}
	if got, err := json.Marshal(graph); err != nil {
		t.Fatal(err)
	} else if expected, err := json.Marshal(want); err != nil || !bytes.Equal(got, expected) {
		t.Fatalf("got %s, expected %s (%v)", got, expected, err)
	}
	printed, err := engine.Format(ctx, graph, options)
	if err != nil {
		t.Fatal(err)
	}
	again, err := engine.Parse(ctx, printed, options)
	if err != nil || again.Nodes[1].ID != "publish" {
		t.Fatal(err)
	}
	names, err := engine.Schemas(ctx)
	if err != nil || strings.Join(names, ",") != "Graph,Dag,Multigraph" {
		t.Fatal(err, names)
	}
	schema, err := engine.Schema(ctx, "Dag")
	if err != nil || !schema.Rules.Acyclic || schema.Fields == nil || len(schema.Fields) != 0 {
		t.Fatal(err, schema)
	}
	hint, err := engine.Expected(ctx, "Dag { entry: a a: Node b: Node requires a.", options)
	if err != nil || hint.Kind != "outcome" {
		t.Fatal(err, hint)
	}
	if schema.Ports[0].Role != "outcome" || schema.Ports[2].Role != "route" || schema.Ports[0].Payload != "unit" {
		t.Fatal(schema.Ports)
	}
	hint, err = engine.Expected(ctx, "Dag { check: ", options)
	if err != nil || hint == nil || hint.Kind != "nodeKind" || hint.Field != "check" {
		t.Fatal(hint, err)
	}
	hint, err = engine.Expected(ctx, "Dag { a: Node a -fa", options)
	if err != nil || hint == nil || hint.Kind != "edgeKind" || strings.Join(hint.Names, ",") != "pass,fail,fallback" {
		t.Fatal(hint, err)
	}
	hint, err = engine.Expected(ctx, "Dag { a: Data { first: 1 sec", options)
	if err != nil || hint == nil || hint.Kind != "key" || hint.Path != "nodes[0].kind.Data" || strings.Join(hint.Excluded, ",") != "first" {
		t.Fatal(hint, err)
	}
	if !strings.Contains(printed, "review -pass-> publish") {
		t.Fatal(printed)
	}
	graph.Edges[1].To = "missing"
	_, err = engine.Format(ctx, graph, options)
	var failure *graaf.Error
	if !errors.As(err, &failure) || failure.Path != "edges[1].to" || failure.Document != options.Document {
		t.Fatal(err)
	}
}

func TestCounterexampleSpansCountBytes(t *testing.T) {
	engine := engineFor(t)
	broken := strings.NewReplacer("Publish", "🚀", "-> explain", "-> explain -> publish").Replace(string(fixture(t, "graaf")))
	_, err := engine.Parse(t.Context(), broken, options)
	var failure *graaf.Error
	if !errors.As(err, &failure) || failure.Document != options.Document || failure.Path != "nodes[1].requires" || !strings.Contains(err.Error(), "review -fail-> explain -> publish") {
		t.Fatal(err)
	}
	if len(failure.Route) != 2 || broken[failure.Span[0]:failure.Span[1]] != "review.pass" || !strings.Contains(broken[failure.Route[0][0]:failure.Route[0][1]], "explain") {
		t.Fatalf("%+v", failure)
	}
}

func TestIsolatedCallsShareAnEngine(t *testing.T) {
	engine := engineFor(t)
	for i := range 8 {
		t.Run(string(rune('a'+i)), func(t *testing.T) {
			t.Parallel()
			cycle := "Graph { entry: id id: Node id -> id }"
			if _, err := engine.Parse(t.Context(), cycle, graaf.Options{}); err != nil {
				t.Fatal(err)
			}
			if _, err := engine.Parse(t.Context(), cycle, options); err == nil {
				t.Fatal("wrong schema accepted")
			}
			if _, err := engine.Parse(t.Context(), strings.Replace(cycle, "Graph", "Dag", 1), options); err == nil {
				t.Fatal("cycle accepted")
			}
		})
	}
}

func TestGraphsConstructedInGoUseAnEmptyEdgeListByDefault(t *testing.T) {
	engine := engineFor(t)
	ctx := t.Context()
	graph := graaf.Graph{Entry: "a", Nodes: []graaf.Node{{ID: "a"}}}
	source, err := engine.Format(ctx, graph, graaf.Options{})
	if err != nil {
		t.Fatal(err)
	}
	read, err := engine.Parse(ctx, source, graaf.Options{})
	if err != nil || len(read.Edges) != 0 || read.Nodes[0].ID != "a" {
		t.Fatal(err, read)
	}
	ctx, cancel := context.WithCancel(ctx)
	cancel()
	if _, err := engine.Parse(ctx, source, graaf.Options{}); !errors.Is(err, context.Canceled) {
		t.Fatal(err)
	}
}

func TestRawDataPreservesJSONNumbersAndNull(t *testing.T) {
	engine := engineFor(t)
	ctx := t.Context()
	graph, err := engine.Parse(ctx, "Graph { entry: a a: Data(18446744073709551615) b: Data(null) a -> b }", graaf.Options{})
	if err != nil {
		t.Fatal(err)
	}
	if string(graph.Nodes[0].Kind.Data) != "18446744073709551615" || string(graph.Nodes[1].Kind.Data) != "null" {
		t.Fatal(graph)
	}
	if _, err := engine.Format(ctx, graph, graaf.Options{}); err != nil {
		t.Fatal(err)
	}
}

func TestInvalidUTF8KeepsTheOriginalFileAndBytePosition(t *testing.T) {
	engine := engineFor(t)
	ctx := t.Context()
	prefix := "Graph { entry: a a: Data(\"🚀\uFFFD"
	if _, err := engine.Parse(ctx, prefix+"\") }", graaf.Options{}); err != nil {
		t.Fatal(err)
	}
	source := prefix + "\xff\") }"
	opts := graaf.Options{Document: "invalid.graaf"}
	_, parseErr := engine.Parse(ctx, source, opts)
	_, hintErr := engine.Expected(ctx, source, opts)
	for _, err := range []error{parseErr, hintErr} {
		var failure *graaf.Error
		if !errors.As(err, &failure) || failure.Document != opts.Document || failure.Path != "$" ||
			failure.Span == nil || *failure.Span != (graaf.Span{len(prefix), len(prefix) + 1}) {
			t.Errorf("expected a diagnostic at byte %d, got %v", len(prefix), err)
		}
	}
}

func TestStructuralGraphsAndConjunctions(t *testing.T) {
	e := engineFor(t)
	ctx := t.Context()
	read := func(file string) []byte {
		data, err := os.ReadFile("../fixtures/" + file)
		if err != nil {
			t.Fatal(err)
		}
		return data
	}
	shape := graaf.Options{Schema: "Multigraph"}
	network, err := e.Parse(ctx, string(read("network.graaf")), shape)
	if err != nil {
		t.Fatal(err)
	}
	var expected graaf.Multigraph
	// Kind.Data preserves raw bytes. Compare the same compact encoding.
	var compact bytes.Buffer
	if err := json.Compact(&compact, read("network.json")); err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(compact.Bytes(), &expected); err != nil {
		t.Fatal(err)
	}
	if _, err := e.Format(ctx, expected, shape); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(network, expected) {
		t.Fatal(network)
	}
	flow, err := e.Parse(ctx, string(read("required.graaf")), options)
	if err != nil || strings.Join(flow.Nodes[2].RequiresAll, ",") != "a.pass,b.fail" {
		t.Fatal(err, flow)
	}
	for _, pair := range []struct {
		graph graaf.Graph
		opts  graaf.Options
	}{{network, shape}, {flow, options}} {
		source, err := e.Format(ctx, pair.graph, pair.opts)
		if err != nil {
			t.Fatal(err)
		}
		reopened, err := e.Parse(ctx, source, pair.opts)
		if err != nil || !reflect.DeepEqual(reopened, pair.graph) {
			t.Fatal(err, reopened)
		}
	}
	_, err = e.Parse(ctx, "Dag { entry: a a: Node b: Node a -> b a -fail-> b }", options)
	var failure *graaf.Error
	if !errors.As(err, &failure) || failure.Conflict == nil || failure.Conflict.Path != "edges[0].to" || *failure.Conflict.Span == *failure.Span {
		t.Fatal(err)
	}
}

func TestQueriesKeepOriginalNodeIDsArrowPositionsAndEvidence(t *testing.T) {
	e, ctx := engineFor(t), t.Context()
	text := "// 🚀\r\n" + string(fixture(t, "graaf"))
	doc, err := e.ParseWithSpans(ctx, text, options)
	if err != nil || !doc.HasComments {
		t.Fatal(err, doc)
	}
	g, err := e.Check(ctx, doc.Graph, options)
	if err != nil || !reflect.DeepEqual(g, doc.Graph) {
		t.Fatal(err, g)
	}
	if shape, err := e.JSONSchema(ctx, "Dag"); err != nil || shape["x-graaf"] == nil {
		t.Fatal(err, shape)
	}
	if ports, err := e.SuggestEdges(ctx, nil, nil, options); err != nil || ports[1].Name != "fail" {
		t.Fatal(err, ports)
	}
	if size, err := e.IndexBytes(ctx, g, options); err != nil || size == 0 {
		t.Fatal(err, size)
	}
	if node, err := e.NodeAt(ctx, g, 1, options); err != nil || node == nil || *node != "publish" {
		t.Fatal(err, node)
	}
	if pos, err := e.NodeIndex(ctx, g, "publish", options); err != nil || pos != 1 {
		t.Fatal(err, pos)
	}
	if values, err := e.Outcomes(ctx, g, options); err != nil || values[1][0] != "fail" {
		t.Fatal(err, values)
	}
	if ids, err := e.ReachableFrom(ctx, g, "review", options); err != nil || strings.Join(ids, ",") != "review,publish,explain" {
		t.Fatal(err, ids)
	}
	if next, err := e.Successors(ctx, g, "review", options); err != nil || next[1] != (graaf.Neighbor{Node: "explain", Edge: 1}) {
		t.Fatal(err, next)
	}
	if prev, err := e.Predecessors(ctx, g, "publish", options); err != nil || prev[0].Node != "review" {
		t.Fatal(err, prev)
	}
	path, err := e.ShortestPath(ctx, g, "review", "publish", options)
	if err != nil || path == nil || path.Edges[0] != 0 {
		t.Fatal(err, path)
	}
	paths, err := e.SimplePaths(ctx, g, "review", "publish", 1, 1, options)
	if err != nil || !reflect.DeepEqual(paths, []graaf.Path{*path}) {
		t.Fatal(err, paths)
	}
	selection := options
	selection.Selection = []int{}
	if p, err := e.ShortestPath(ctx, g, "review", "publish", selection); err != nil || p != nil {
		t.Fatal(err, p)
	}
	spans, err := e.EdgeSpans(ctx, text, path.Edges, options)
	if err != nil || spans[0] != doc.Locations["edges[0]"] || text[spans[0][0]:spans[0][1]] != "review -pass-> publish" {
		t.Fatal(err, spans)
	}
	if yes, err := e.Dominates(ctx, g, "review", "review", "publish", options); err != nil || !yes {
		t.Fatal(err, yes)
	}
	if cycle, err := e.Cycle(ctx, g, options); err != nil || cycle != nil {
		t.Fatal(err, cycle)
	}
	if back, err := e.BackEdges(ctx, g, "review", options); err != nil || len(back) != 0 {
		t.Fatal(err, back)
	}
	if order, err := e.TopologicalOrder(ctx, g, options); err != nil || order.Order[0] != "review" {
		t.Fatal(err, order)
	}
	if groups, err := e.StronglyConnectedComponents(ctx, g, options); err != nil || len(groups) != 3 {
		t.Fatal(err, groups)
	}
	tree, err := e.ReachabilityFrom(ctx, g, "review", options)
	if err != nil {
		t.Fatal(err)
	}
	if ok, err := e.VerifyReachability(ctx, g, "review", tree, options); err != nil || !ok {
		t.Fatal(err, ok)
	}
	tree.TreeEdges = []int{1, 1}
	if ok, err := e.VerifyReachability(ctx, g, "review", tree, options); err != nil || ok {
		t.Fatal(err, ok)
	}
	required, err := e.Requirement(ctx, "review", "pass", options)
	if err != nil {
		t.Fatal(err)
	}
	claim := graaf.Claim{Kind: "arrival", At: "publish", Requires: required}
	verdict, err := e.Prove(ctx, g, claim, options)
	if err != nil || verdict.Status != "proven" || *verdict.Evidence.Trace.Outcomes[0] != "pass" {
		t.Fatal(err, verdict)
	}
	if other, err := e.Prove(ctx, g, claim, selection); err != nil || other.Status != "unsupported" {
		t.Fatal(err, other)
	}

	field := []graaf.Part{graaf.Key("nodes"), graaf.Index(1), graaf.Key("label")}
	if key, err := e.FieldPath(ctx, field, options); err != nil || key != "nodes[1].label" {
		t.Fatal(err, key)
	}
	updated, err := e.Edit(ctx, text, []graaf.Edit{{Op: "set", Path: field, Value: json.RawMessage(`"Ship"`)}}, options)
	if err != nil || updated != strings.Replace(text, "Publish", "Ship", 1) {
		t.Fatal(err, updated)
	}
	after, err := e.Parse(ctx, updated, options)
	if err != nil {
		t.Fatal(err)
	}
	if preview, err := e.Preview(ctx, text, after, options); err != nil || preview.IsRewrite || preview.Source != updated {
		t.Fatal(err, preview)
	}
	report, err := e.Compare(ctx, g, after, nil, []graaf.Claim{claim}, options)
	if err != nil || report.Policies[0].After.Status != "proven" {
		t.Fatal(err, report)
	}
	if byID, err := e.CompareBy(ctx, g, after, "/id", options); err != nil || !reflect.DeepEqual(byID.Changes, report.Changes) {
		t.Fatal(err, byID)
	}
}

func TestEditorsCanLocateAndPrintFragments(t *testing.T) {
	ctx, engine := t.Context(), engineFor(t)
	source := string(fixture(t, "graaf"))
	doc, err := engine.ParseWithSpans(ctx, source, options)
	if err != nil {
		t.Fatal(err)
	}
	if span := doc.Arrows[0]; source[span[0]:span[1]] != "-pass->" {
		t.Fatal(span)
	}
	at, err := engine.SyntaxAt(ctx, source, doc.Locations["nodes[1].label"][0], options)
	if err != nil || at.Key == nil || source[at.Key[0]:at.Key[1]] != "label" {
		t.Fatal(err, at)
	}
	if text, err := engine.NodeText(ctx, doc.Graph.Nodes[0], options); err != nil || text != "review: Node" {
		t.Fatal(err, text)
	}
	if text, err := engine.EdgeText(ctx, doc.Graph.Edges[1], options); err != nil || text != "review -fail-> explain" {
		t.Fatal(err, text)
	}
	if text, err := engine.DataText(ctx, json.RawMessage("null"), options); err != nil || text != "null" {
		t.Fatal(err, text)
	}
	if yes, err := engine.IsIdentifier(ctx, "ship-2", options); err != nil || !yes {
		t.Fatal(err, yes)
	}
	if field, err := engine.ResolveField(ctx, "limits", options); err != nil || field != nil {
		t.Fatal(err, field)
	}
	var failure *graaf.Error
	if _, err := engine.IsReserved(ctx, "bad", "type", options); !errors.As(err, &failure) || failure.Path != "field" {
		t.Fatal(err)
	}
	if ok, err := engine.SupportsDot(ctx, "link", graaf.Options{Schema: "Multigraph"}); err != nil || ok {
		t.Fatal(err, ok)
	}
	if port, err := engine.CheckEndpoints(ctx, "pass", "Node", "Data", options); err != nil || port.Role != "outcome" {
		t.Fatal(err, port)
	}
	if parts, err := engine.RequirementParts(ctx, "review.pass", options); err != nil || parts.Node != "review" || parts.Outcome != "pass" {
		t.Fatal(err, parts)
	}
}

func TestAnEmptyStructuralGraphCanBeConstructedInGo(t *testing.T) {
	ctx, engine := t.Context(), engineFor(t)
	opts := graaf.Options{Schema: graaf.SchemaNameMultigraph}
	var empty graaf.Multigraph
	checked, err := engine.Check(ctx, empty, opts)
	if err != nil {
		t.Fatal(err)
	}
	if checked.Nodes == nil || checked.Edges == nil {
		t.Fatal(checked)
	}
	diff, err := engine.Compare(ctx, checked, empty, nil, nil, opts)
	if err != nil || !diff.IsEmpty {
		t.Fatal(diff, err)
	}
}

func TestNilListsAreEmptyUnlessTheySelectEdges(t *testing.T) {
	ctx, engine := t.Context(), engineFor(t)
	input := string(fixture(t, "graaf"))
	if source, err := engine.Edit(ctx, input, nil, options); err != nil || source != input {
		t.Errorf("empty change set: %q, %v", source, err)
	}
	if spans, err := engine.EdgeSpans(ctx, input, nil, options); err != nil || len(spans) != 0 {
		t.Errorf("empty path: %v, %v", spans, err)
	}
	if key, err := engine.FieldPath(ctx, nil, options); err != nil || key != "" {
		t.Errorf("empty field path: %q, %v", key, err)
	}
	graph, err := engine.Parse(ctx, input, options)
	if err != nil {
		t.Fatal(err)
	}
	if links, err := engine.Successors(ctx, graph, "review", options); err != nil || len(links) != 2 {
		t.Fatal(links, err)
	}
	none := options
	none.Selection = []int{}
	if links, err := engine.Successors(ctx, graph, "review", none); err != nil || len(links) != 0 {
		t.Fatal(links, err)
	}
}
