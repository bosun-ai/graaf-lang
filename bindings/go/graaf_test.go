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
	var expected graaf.Graph
	// Kind.Data preserves raw bytes. Compare the same compact encoding.
	var compact bytes.Buffer
	if err := json.Compact(&compact, read("network.json")); err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(compact.Bytes(), &expected); err != nil {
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
