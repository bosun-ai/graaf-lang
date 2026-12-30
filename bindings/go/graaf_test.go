package graaf_test

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"os"
	"reflect"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/bosun-ai/graaf-lang/bindings/go"
)

// Compile the reader once, as a service using the package would.
var reader *graaf.Engine

func TestStringChoicesSurviveADefinitionRoundTrip(t *testing.T) {
	ctx := t.Context()
	schema, err := reader.Schema().Load(ctx, "testdata/transit.schema.graaf")
	if err != nil {
		t.Fatal(err)
	}
	edited := schema.Definition()
	modes := edited.Relations[0].Fields["by"].Choices()
	if !slices.Equal(modes, []string{"bus", "rail"}) {
		t.Fatal(modes)
	}
	modes[1] = "boat"
	edited.Relations[0].Fields["by"] = graaf.Enum(modes...)
	modes[1] = "air"
	source := `Transit { a: Stop b: Stop a -ride { by: "rail" }-> b }`
	if _, err := schema.Parse(ctx, "map.graaf", source); err != nil {
		t.Fatal(err)
	}
	copy, err := reader.Schema().FromDefinition(ctx, "copy.json", edited)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := copy.Parse(ctx, "map.graaf", strings.Replace(source, "rail", "boat", 1)); err != nil {
		t.Fatal(err)
	}
	_, err = copy.Parse(ctx, "map.graaf", source)
	var failure *graaf.Error
	if !errors.As(err, &failure) || failure.Document != "map.graaf" || failure.Path != "edges[0].relation.ride.by" {
		t.Fatal(err)
	}
	edited.Relations[0].Fields["by"] = graaf.Enum()
	if _, err := reader.Schema().FromDefinition(ctx, "empty.json", edited); !errors.As(err, &failure) || failure.Path != "relations[0].fields.by.enum" {
		t.Fatal(err)
	}
}

func TestScalarDescribesEitherANamedTypeOrChoices(t *testing.T) {
	value := graaf.ScalarString
	for _, invalid := range []string{`{}`, `null`, `{"enum":null}`, `{"enum":["a"],"unknown":0}`} {
		if err := json.Unmarshal([]byte(invalid), &value); err == nil || value.Name() != "String" || value.Choices() != nil {
			t.Fatal(invalid, value)
		}
	}
	if err := json.Unmarshal([]byte(`{"enum":["a"]}`), &value); err != nil || value.Name() != "enum" {
		t.Fatal(value, err)
	}
}

func TestTypedJSONKeepsOnlyArrowValuesOptional(t *testing.T) {
	ctx := t.Context()
	raw := `{"name":"Map","kinds":[{"name":"Town","definition":"Unit"}],"relations":[{"from":"Town","to":"Town","definition":{"edge":"road"},"value":null}]}`
	var definition graaf.SchemaDefinition
	if err := json.Unmarshal([]byte(raw), &definition); err != nil {
		t.Fatal(err)
	}
	schema, err := reader.Schema().FromDefinition(ctx, "map.json", definition)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := schema.Parse(ctx, "map.graaf", "Map { a: Town b: Town a -road-> b }"); err != nil {
		t.Fatal(err)
	}
	for _, invalid := range []string{`{"Node":null}`, `{"Record":{"name":null}}`} {
		var shape graaf.NodeShape
		if err := json.Unmarshal([]byte(invalid), &shape); err == nil {
			t.Fatal(invalid)
		}
	}
}

func TestTypedJSONRejectsNullInChoicesAndPreservesEmptyStrings(t *testing.T) {
	for _, data := range []string{`{"enum":[null,"rail"]}`, `{"Enum":["rail"]}`, `{"enum":[1]}`} {
		var value graaf.Scalar
		if err := json.Unmarshal([]byte(data), &value); err == nil {
			t.Fatal("unexpected choices", data, value.Choices())
		}
	}
	var value graaf.Scalar
	if err := json.Unmarshal([]byte(`{"enum":["","rail"]}`), &value); err != nil || !slices.Equal(value.Choices(), []string{"", "rail"}) {
		t.Fatal(value.Choices(), err)
	}
}

func TestEditingAnArrowTypeLeavesTheOriginalSchemaIntact(t *testing.T) {
	ctx := t.Context()
	schema, err := reader.Schema().FromStrAt(ctx, "map.graaf", `Schema { name: "Map" Town: Unit Town -edge("road")-> Town { value: {enum: ["rail"]} } }`)
	if err != nil {
		t.Fatal(err)
	}
	edited := schema.Definition()
	if err := json.Unmarshal([]byte(`{"enum":["boat"]}`), &edited.Relations[0].Value); err != nil {
		t.Fatal(err)
	}
	if _, err := schema.Parse(ctx, "map.graaf", `Map { a: Town b: Town a -road("rail")-> b }`); err != nil {
		t.Fatal(err)
	}
}

func TestSchemaFileSuppliesCheckedGraphsAndEditorHints(t *testing.T) {
	ctx := context.Background()
	schema, err := reader.Schema().Load(ctx, "testdata/library.schema.graaf")
	if err != nil {
		t.Fatal(err)
	}
	author, book, edition := "Author", "Book", "Edition"
	for _, pair := range []struct {
		from, to *string
		want     []string
	}{
		{nil, nil, []string{"owns"}},
		{&author, &book, []string{"owns"}},
		{&author, &edition, nil},
	} {
		names, err := schema.SuggestEdges(ctx, pair.from, pair.to)
		if err != nil || !slices.Equal(names, pair.want) {
			t.Fatalf("suggestions: got %v, want %v, error %v", names, pair.want, err)
		}
	}
	text := string(fixture(t, "library.graaf"))
	graph, err := schema.Parse(ctx, "library.graaf", text)
	if err != nil {
		t.Fatal(err)
	}
	if graph.Name != "Library" || !bytes.Contains(graph.Nodes[1].Payload, []byte("1968")) || string(graph.Edges[1].Payload) != `{"since":1971}` {
		t.Fatalf("unexpected graph: %#v", graph)
	}
	if !slices.Equal(graph.Outgoing[0], []graaf.IndexedLink{{Node: 1, Edge: 0}}) {
		t.Fatalf("outgoing: %v", graph.Outgoing)
	}
	doc, err := schema.ParseWithSpans(ctx, "library.graaf", text)
	if err != nil {
		t.Fatal(err)
	}
	span := doc.Locations["edges[0].relation.owns.since"]
	if !reflect.DeepEqual(doc.Graph, graph) || text[span[0]:span[1]] != "1968" {
		t.Fatalf("locations: %v", doc.Locations)
	}
	edited := schema.Definition()
	edited.Kinds[1].Definition.Record["year"] = graaf.ScalarString
	other, err := reader.Schema().FromDefinition(ctx, "new.json", edited)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := other.Parse(ctx, "library.graaf", text); err == nil {
		t.Fatal("mutated schema accepted a number")
	}
	if _, err := schema.Parse(ctx, "library.graaf", text); err != nil {
		t.Fatal(err)
	}
	prefix, _, _ := strings.Cut(text, "-> book")
	hint, err := schema.Expected(ctx, prefix+"-> ")
	if err != nil || hint == nil || !slices.Equal(hint.Nodes, []string{"book"}) {
		t.Fatalf("%v %v", hint, err)
	}
	encoded, err := json.Marshal(schema.Definition())
	if err != nil {
		t.Fatal(err)
	}
	copy, err := reader.Schema().FromJSONAt(ctx, "copy.json", string(encoded))
	if err != nil {
		t.Fatal(err)
	}
	formatted, err := schema.Format(ctx, "library.graaf", text)
	if err != nil {
		t.Fatal(err)
	}
	roundTrip, err := copy.Parse(ctx, "copy.graaf", formatted)
	if err != nil || !reflect.DeepEqual(roundTrip, graph) {
		t.Fatalf("round trip: %v %v", roundTrip, err)
	}
	source, err := copy.ToString(ctx)
	if err != nil {
		t.Fatal(err)
	}
	_, err = reader.Schema().FromStrAt(ctx, "bad.schema.graaf", strings.Replace(source, "-> Edition", "-> Typo", 1))
	var failure *graaf.Error
	if !errors.As(err, &failure) || failure.Path != "relations[1].to" {
		t.Fatalf("wrong schema diagnostic: %v", err)
	}
	bad := strings.Replace(text, "-> book", "-> first", 1)
	_, err = schema.Parse(ctx, "bad.graaf", bad)
	if !errors.As(err, &failure) || failure.Document != "bad.graaf" || failure.Path != "edges[0].relation" || failure.Span == nil || bad[failure.Span[0]:failure.Span[1]] != "owns" {
		t.Fatalf("wrong pair diagnostic: %v", err)
	}
	_, err = schema.Parse(ctx, "bad.graaf", strings.Replace(text, "since: 1968", `since: "1968"`, 1))
	if !errors.As(err, &failure) || failure.Path != "edges[0].relation.owns.since" {
		t.Fatalf("wrong payload diagnostic: %v", err)
	}
}

func TestMain(m *testing.M) {
	ctx := context.Background()
	var err error
	reader, err = graaf.New(ctx)
	if err != nil {
		panic(err)
	}
	result := m.Run()
	if err := reader.Close(ctx); err != nil {
		panic(err)
	}
	os.Exit(result)
}

func fixture(t *testing.T, name string) []byte {
	t.Helper()
	contents, err := os.ReadFile("testdata/" + name)
	if err != nil {
		t.Fatal(err)
	}
	return contents
}

var options = graaf.Options{Schema: "Dag", Document: "graphs/release.graaf"}

func TestRoundTripThroughTheEmbeddedReader(t *testing.T) {
	engine := reader
	ctx := t.Context()
	checked, err := engine.FromStr(ctx, string(fixture(t, "publish.graaf")), options)
	if err != nil {
		t.Fatal(err)
	}
	graph := checked.Graph()
	if graph.Nodes[1].ID != "publish" || !reflect.DeepEqual(graph.Nodes[1].Requires, graaf.Requirements{"review.pass"}) {
		t.Fatal(graph)
	}
	var want graaf.Graph
	if err := json.Unmarshal(fixture(t, "publish.json"), &want); err != nil {
		t.Fatal(err)
	}
	if got, err := json.Marshal(graph); err != nil {
		t.Fatal(err)
	} else if expected, err := json.Marshal(want); err != nil || !bytes.Equal(got, expected) {
		t.Fatalf("got %s, expected %s (%v)", got, expected, err)
	}
	printed, err := engine.ToString(ctx, graph, options)
	if err != nil {
		t.Fatal(err)
	}
	again, err := engine.FromStr(ctx, printed, options)
	if err != nil || again.Graph().Nodes[1].ID != "publish" {
		t.Fatal(err)
	}
	names, err := engine.Schemas(ctx)
	if err != nil || !slices.Equal(names, []graaf.SchemaName{graaf.SchemaNameGraph, graaf.SchemaNameDag, graaf.SchemaNameMultigraph}) {
		t.Fatal(err, names)
	}
	schema, err := engine.SchemaFor(ctx, "Dag")
	if err != nil || !schema.Rules.Acyclic || schema.Fields.Declarations == nil || len(schema.Fields.Declarations) != 0 {
		t.Fatal(err, schema)
	}
	hint, err := engine.Expected(ctx, "Dag { entry: a a: Node b: Node requires a.", options)
	if err != nil || hint.Kind != "outcome" {
		t.Fatal(err, hint)
	}
	if schema.Ports[0].Role != graaf.EdgeRoleOutcome || schema.Ports[2].Role != "route" || schema.Ports[0].Payload != "unit" {
		t.Fatal(schema.Ports)
	}
	hint, err = engine.Expected(ctx, "Dag { check: ", options)
	if err != nil || hint == nil || hint.Kind != "nodeKind" || hint.Field != "check" {
		t.Fatal(hint, err)
	}
	hint, err = engine.Expected(ctx, "Dag { a: Node b: Node a -fail-> b", options)
	if err != nil || hint == nil || hint.Kind != graaf.ExpectedKindEdgeTarget || !slices.Equal(hint.Nodes, []string{"a", "b"}) {
		t.Fatal(hint, err)
	}
	hint, err = engine.Expected(ctx, "Dag { a: Node a -fa", options)
	if err != nil || hint == nil || hint.Kind != graaf.ExpectedKindEdgeKind || strings.Join(hint.Names, ",") != "pass,fail,fallback" {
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
	_, err = engine.ToString(ctx, graph, options)
	var failure *graaf.Error
	if !errors.As(err, &failure) || failure.Path != "edges[1].to" || failure.Document != options.Document {
		t.Fatal(err)
	}
}

func TestCounterexampleSpansCountBytes(t *testing.T) {
	engine := reader
	broken := strings.NewReplacer("Publish", "🚀", "-> explain", "-> explain -> publish").Replace(string(fixture(t, "publish.graaf")))
	_, err := engine.FromStr(t.Context(), broken, options)
	var failure *graaf.Error
	if !errors.As(err, &failure) || failure.Document != options.Document || failure.Path != "nodes[1].requires" || !strings.Contains(err.Error(), "review -fail-> explain -> publish") {
		t.Fatal(err)
	}
	if len(failure.Route) != 2 || broken[failure.Span[0]:failure.Span[1]] != "review.pass" || !strings.Contains(broken[failure.Route[0][0]:failure.Route[0][1]], "explain") {
		t.Fatalf("%+v", failure)
	}
}

func TestIsolatedCallsShareAnEngine(t *testing.T) {
	engine := reader
	for i := range 8 {
		t.Run(string(rune('a'+i)), func(t *testing.T) {
			t.Parallel()
			cycle := "Graph { entry: id id: Node id -> id }"
			if _, err := engine.FromStr(t.Context(), cycle, graaf.Options{}); err != nil {
				t.Fatal(err)
			}
			if _, err := engine.FromStr(t.Context(), cycle, options); err == nil {
				t.Fatal("wrong schema accepted")
			}
			if _, err := engine.FromStr(t.Context(), strings.Replace(cycle, "Graph", "Dag", 1), options); err == nil {
				t.Fatal("cycle accepted")
			}
		})
	}
}

func TestGraphsConstructedInGoUseAnEmptyEdgeListByDefault(t *testing.T) {
	engine := reader
	ctx := t.Context()
	graph := graaf.Graph{Entry: "a", Nodes: []graaf.Node{{ID: "a"}}}
	source, err := engine.ToString(ctx, graph, graaf.Options{})
	if err != nil {
		t.Fatal(err)
	}
	read, err := engine.FromStr(ctx, source, graaf.Options{})
	if err != nil || len(read.Graph().Edges) != 0 || read.Graph().Nodes[0].ID != "a" {
		t.Fatal(err, read)
	}
	ctx, cancel := context.WithCancel(ctx)
	cancel()
	if _, err := engine.FromStr(ctx, source, graaf.Options{}); !errors.Is(err, context.Canceled) {
		t.Fatal(err)
	}
}

func TestRawDataPreservesJSONNumbersAndNull(t *testing.T) {
	engine := reader
	ctx := t.Context()
	checked, err := engine.FromStr(ctx, "Graph { entry: a a: Data(18446744073709551615) b: Data(null) a -> b }", graaf.Options{})
	if err != nil {
		t.Fatal(err)
	}
	graph := checked.Graph()
	if string(graph.Nodes[0].Kind.Data) != "18446744073709551615" || string(graph.Nodes[1].Kind.Data) != "null" {
		t.Fatal(graph)
	}
	if _, err := engine.ToString(ctx, graph, graaf.Options{}); err != nil {
		t.Fatal(err)
	}
}

func TestInvalidUTF8KeepsTheOriginalFileAndBytePosition(t *testing.T) {
	engine := reader
	ctx := t.Context()
	prefix := "Graph { entry: a a: Data(\"🚀\uFFFD"
	if _, err := engine.FromStr(ctx, prefix+"\") }", graaf.Options{}); err != nil {
		t.Fatal(err)
	}
	source := prefix + "\xff\") }"
	opts := graaf.Options{Document: "invalid.graaf"}
	_, parseErr := engine.FromStr(ctx, source, opts)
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
	e := reader
	ctx := t.Context()
	shape := graaf.Options{Schema: "Multigraph"}
	network, err := e.FromStr(ctx, string(fixture(t, "network.graaf")), shape)
	if err != nil {
		t.Fatal(err)
	}
	var expected graaf.Multigraph
	// Kind.Data preserves raw bytes. Compare the same compact encoding.
	var compact bytes.Buffer
	if err := json.Compact(&compact, fixture(t, "network.json")); err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(compact.Bytes(), &expected); err != nil {
		t.Fatal(err)
	}
	if _, err := e.ToString(ctx, expected, shape); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(network.Graph(), expected) {
		t.Fatal(network)
	}
	flow, err := e.FromStr(ctx, string(fixture(t, "required.graaf")), options)
	if err != nil || !reflect.DeepEqual(flow.Graph().Nodes[2].Requires, graaf.Requirements{"a.pass", "b.fail"}) {
		t.Fatal(err, flow)
	}
	for _, pair := range []struct {
		graph graaf.Graph
		opts  graaf.Options
	}{{network.Graph(), shape}, {flow.Graph(), options}} {
		source, err := e.ToString(ctx, pair.graph, pair.opts)
		if err != nil {
			t.Fatal(err)
		}
		reopened, err := e.FromStr(ctx, source, pair.opts)
		if err != nil || !reflect.DeepEqual(reopened.Graph(), pair.graph) {
			t.Fatal(err, reopened)
		}
	}
	_, err = e.FromStr(ctx, "Dag { entry: a a: Node b: Node a -> b a -fail-> b }", options)
	var failure *graaf.Error
	if !errors.As(err, &failure) || failure.Conflict == nil || failure.Conflict.Path != "edges[0].to" || *failure.Conflict.Span == *failure.Span {
		t.Fatal(err)
	}
}

func TestQueriesKeepOriginalNodeIDsArrowPositionsAndEvidence(t *testing.T) {
	e, ctx := reader, t.Context()
	text := "// 🚀\r\n" + string(fixture(t, "publish.graaf"))
	doc, err := e.ParseDocument(ctx, options.Document, text, options)
	if err != nil || !doc.HasComments() {
		t.Fatal(err, doc)
	}
	g, err := e.NewChecked(ctx, doc.Checked().Graph(), options)
	if err != nil || !reflect.DeepEqual(g.Graph(), doc.Checked().Graph()) {
		t.Fatal(err, g)
	}
	view := g.Analysis()
	schema, err := e.SchemaFor(ctx, "Dag")
	if err != nil {
		t.Fatal(err)
	}
	if shape, err := e.Schemars().SchemaFor(ctx, "Dag"); err != nil || shape["x-graaf"] == nil {
		t.Fatal(err, shape)
	}
	if ports, err := schema.SuggestEdges(ctx, nil, nil); err != nil || ports[1].Name != "fail" {
		t.Fatal(err, ports)
	}
	if size, err := g.IndexBytes(ctx); err != nil || size == 0 {
		t.Fatal(err, size)
	}
	if node, err := g.NodeAt(ctx, 1); err != nil || node == nil || *node != "publish" {
		t.Fatal(err, node)
	}
	if pos, err := view.Node(ctx, "publish"); err != nil || pos != 1 {
		t.Fatal(err, pos)
	}
	if values, err := g.Outcomes(ctx); err != nil || values[1][0] != "fail" {
		t.Fatal(err, values)
	}
	if ids, err := view.ReachableFrom(ctx, "review"); err != nil || strings.Join(ids, ",") != "review,publish,explain" {
		t.Fatal(err, ids)
	}
	if next, err := view.Successors(ctx, "review"); err != nil || next[1] != (graaf.Link{Node: "explain", Edge: 1}) {
		t.Fatal(err, next)
	}
	if prev, err := view.Predecessors(ctx, "publish"); err != nil || prev[0].Node != "review" {
		t.Fatal(err, prev)
	}
	path, err := view.ShortestPath(ctx, "review", "publish")
	if err != nil || path == nil || path.Edges[0] != 0 {
		t.Fatal(err, path)
	}
	paths, err := view.SimplePaths(ctx, "review", "publish", 1, 1)
	if err != nil || !reflect.DeepEqual(paths, []graaf.Path{*path}) {
		t.Fatal(err, paths)
	}
	selection := view.Select([]int{})
	if p, err := selection.ShortestPath(ctx, "review", "publish"); err != nil || p != nil {
		t.Fatal(err, p)
	}
	spans, err := path.EdgeSpans(ctx, doc)
	if err != nil || spans[0] != doc.Locations()["edges[0]"] || text[spans[0][0]:spans[0][1]] != "review -pass-> publish" {
		t.Fatal(err, spans)
	}
	if yes, err := view.Dominates(ctx, "review", "review", "publish"); err != nil || !yes {
		t.Fatal(err, yes)
	}
	if cycle, err := view.Cycle(ctx); err != nil || cycle != nil {
		t.Fatal(err, cycle)
	}
	if back, err := view.BackEdges(ctx, "review"); err != nil || len(back) != 0 {
		t.Fatal(err, back)
	}
	if order, err := view.TopologicalOrder(ctx); err != nil || order.Order[0] != "review" {
		t.Fatal(err, order)
	}
	if groups, err := view.StronglyConnectedComponents(ctx); err != nil || len(groups) != 3 {
		t.Fatal(err, groups)
	}
	tree, err := g.ReachabilityFrom(ctx, "review")
	if err != nil {
		t.Fatal(err)
	}
	if ok, err := tree.Verify(ctx, g, "review"); err != nil || !ok {
		t.Fatal(err, ok)
	}
	tree.TreeEdges = []int{1, 1}
	if ok, err := tree.Verify(ctx, g, "review"); err != nil || ok {
		t.Fatal(err, ok)
	}
	required, err := e.NewRequirement(ctx, "review", "pass", options)
	if err != nil {
		t.Fatal(err)
	}
	claim := graaf.Claim{Kind: graaf.ClaimKindArrival, At: "publish", Requires: required}
	verdict, err := view.Prove(ctx, claim)
	if err != nil || verdict.Status != graaf.VerdictStatusProven || *verdict.Evidence.Trace.Outcomes[0] != "pass" {
		t.Fatal(err, verdict)
	}
	if other, err := selection.Prove(ctx, claim); err != nil || other.Status != "unsupported" {
		t.Fatal(err, other)
	}

	field := []graaf.Segment{graaf.Key("nodes"), graaf.Index(1), graaf.Key("label")}
	if key, err := e.Segment().Path(ctx, field, options); err != nil || key != "nodes[1].label" {
		t.Fatal(err, key)
	}
	edit := doc.Edit()
	if err := edit.Set(field, json.RawMessage(`"Ship"`)); err != nil {
		t.Fatal(err)
	}
	updated, err := edit.Apply(ctx)
	if err != nil || updated.Source() != strings.Replace(text, "Publish", "Ship", 1) {
		t.Fatal(err, updated)
	}
	after := updated.Checked()
	if preview, err := doc.Preview(ctx, after.Graph()); err != nil || preview.IsRewrite() || preview.Source() != updated.Source() {
		t.Fatal(err, preview)
	}
	report, err := e.Diff().Compare(ctx, g, after, nil, []graaf.Claim{claim})
	if err != nil || report.Policies[0].After.Status != graaf.StatusKindProven || report.Policies[0].Changed() {
		t.Fatal(err, report)
	}
	if byID, err := e.Diff().CompareBy(ctx, g, after, "/id"); err != nil || !reflect.DeepEqual(byID.Changes, report.Changes) {
		t.Fatal(err, byID)
	}
}

func TestEditorsCanLocateAndPrintFragments(t *testing.T) {
	ctx, engine := t.Context(), reader
	source := string(fixture(t, "publish.graaf"))
	checked, locations, syntax, err := engine.Format().WithSyntax(ctx, source, options)
	if err != nil {
		t.Fatal(err)
	}
	if span := syntax.Arrows[0]; source[span[0]:span[1]] != "-pass->" {
		t.Fatal(span)
	}
	at, err := syntax.KeyFor(ctx, locations["nodes[1].label"][0])
	if err != nil || at == nil || source[at[0]:at[1]] != "label" {
		t.Fatal(err, at)
	}
	if text, err := engine.Format().NodeText(ctx, checked.Graph().Nodes[0], options); err != nil || text != "review: Node" {
		t.Fatal(err, text)
	}
	if text, err := engine.Format().EdgeText(ctx, checked.Graph().Edges[1], options); err != nil || text != "review -fail-> explain" {
		t.Fatal(err, text)
	}
	if text, err := engine.Format().DataText(ctx, json.RawMessage("null"), options); err != nil || text != "null" {
		t.Fatal(err, text)
	}
	if yes, err := engine.Schema().IsIdentifier(ctx, "ship-2", options); err != nil || !yes {
		t.Fatal(err, yes)
	}
	schema, err := engine.SchemaFor(ctx, "Dag")
	if err != nil {
		t.Fatal(err)
	}
	if field, err := schema.Fields.Resolve(ctx, "limits"); err != nil || field != nil {
		t.Fatal(err, field)
	}
	structural, err := engine.SchemaFor(ctx, "Multigraph")
	if err != nil {
		t.Fatal(err)
	}
	if ok, err := structural.Ports[0].SupportsDot(ctx); err != nil || ok {
		t.Fatal(err, ok)
	}
	if ok, err := schema.Ports[0].AcceptsSource(ctx, "Node"); err != nil || !ok {
		t.Fatal(err, ok)
	}
	if ok, err := schema.Ports[0].AcceptsTarget(ctx, "Data"); err != nil || !ok {
		t.Fatal(err, ok)
	}
	if err := schema.Ports[0].Check(ctx, "Node", "Data"); err != nil {
		t.Fatal(err)
	}
	if fact, err := engine.RequirementFromStr(ctx, "review.pass", options); err != nil || fact.Node() != "review" || fact.Port() != "pass" {
		t.Fatal(err, fact)
	}
}

func TestAnEmptyStructuralGraphCanBeConstructedInGo(t *testing.T) {
	ctx, engine := t.Context(), reader
	opts := graaf.Options{Schema: graaf.SchemaNameMultigraph}
	var empty graaf.Multigraph
	checked, err := engine.NewChecked(ctx, empty, opts)
	if err != nil {
		t.Fatal(err)
	}
	if checked.Graph().Nodes == nil || checked.Graph().Edges == nil {
		t.Fatal(checked)
	}
	diff, err := engine.Diff().Compare(ctx, checked, checked, nil, nil)
	if err != nil || !diff.IsEmpty {
		t.Fatal(diff, err)
	}
}

func TestAnExplicitEmptyRequirementListCannotDisappear(t *testing.T) {
	ctx := t.Context()
	doc, err := reader.ParseDocument(ctx, "requirements.graaf", "Graph { entry: a a: Node }", graaf.Options{})
	if err != nil {
		t.Fatal(err)
	}
	graph := doc.Checked().Graph()
	node := graaf.Node{ID: "b", Requires: graaf.Requirements{}}
	graph.Nodes = append(graph.Nodes, node)
	opts := graaf.Options{Document: "requirements.graaf"}

	_, checkErr := reader.NewChecked(ctx, graph, opts)
	_, printErr := reader.ToString(ctx, graph, opts)
	insertErr := doc.Edit().Insert(node)
	for action, err := range map[string]error{"check": checkErr, "print": printErr, "insert": insertErr} {
		if err == nil || !strings.Contains(err.Error(), opts.Document) || !strings.Contains(err.Error(), "requires") {
			t.Errorf("%s must report the empty requirements in %s, got %v", action, opts.Document, err)
		}
	}
}

func TestACheckedRevisionRetainsIDsAndPositionsAfterTheReaderCloses(t *testing.T) {
	ctx := t.Context()
	engine, err := graaf.New(ctx)
	if err != nil {
		t.Fatal(err)
	}
	source := "// café 🚀\r\n" + string(fixture(t, "network.graaf"))
	original, err := engine.ParseDocument(ctx, "net.graaf", source, graaf.Options{Schema: graaf.SchemaNameMultigraph})
	if err != nil {
		t.Fatal(err)
	}
	edit := original.Edit()
	if err := edit.Rename("app", "application"); err != nil {
		t.Fatal(err)
	}
	doc, err := edit.Apply(ctx)
	if err != nil {
		t.Fatal(err)
	}
	if err := engine.Close(ctx); err != nil {
		t.Fatal(err)
	}
	id, err := doc.Checked().NodeAt(ctx, 0)
	if err != nil || id == nil || *id != "application" {
		t.Fatal(id, err)
	}
	*id = "external"
	if again, err := doc.Checked().NodeAt(ctx, 0); err != nil || again == nil || *again != "application" {
		t.Fatal(again, err)
	}
	if missing, err := doc.Checked().NodeAt(ctx, 3); err != nil || missing != nil {
		t.Fatal(missing, err)
	}
	locations := doc.Locations()
	spans, err := doc.EdgeSpans(ctx, []int{1, 0, 1})
	want := []graaf.Span{locations["edges[1]"], locations["edges[0]"], locations["edges[1]"]}
	if err != nil || !slices.Equal(spans, want) || !strings.Contains(doc.Source()[spans[0][0]:spans[0][1]], "line: 14") {
		t.Fatal(spans, err)
	}
	var failure *graaf.Error
	_, err = doc.EdgeSpans(ctx, []int{0, -1})
	if !errors.As(err, &failure) || failure.Document != "net.graaf" || failure.Path != "edges[1]" {
		t.Fatal(err)
	}
	_, err = doc.EdgeSpans(ctx, []int{31})
	if !errors.As(err, &failure) || failure.Path != "edges[31]" {
		t.Fatal(err)
	}
	_, err = doc.Checked().NodeAt(ctx, -1)
	if !errors.As(err, &failure) || failure.Path != "index" {
		t.Fatal(err)
	}
	if strconv.IntSize > 32 {
		tooLarge := int(1)
		tooLarge <<= 32
		_, err = doc.EdgeSpans(ctx, []int{tooLarge})
		if !errors.As(err, &failure) || failure.Path != "edges[0]" {
			t.Fatal(err)
		}
	}
	cancelled, cancel := context.WithCancel(ctx)
	cancel()
	_, nodeErr := doc.Checked().NodeAt(cancelled, 0)
	_, edgeErr := doc.EdgeSpans(cancelled, nil)
	if !errors.Is(nodeErr, context.Canceled) || !errors.Is(edgeErr, context.Canceled) {
		t.Fatal(nodeErr, edgeErr)
	}
}

func TestNilListsAreEmptyUnlessTheySelectEdges(t *testing.T) {
	ctx, engine := t.Context(), reader
	input := string(fixture(t, "publish.graaf"))
	doc, err := engine.ParseDocument(ctx, options.Document, input, options)
	if err != nil {
		t.Fatal(err)
	}
	if after, err := doc.Edit().Apply(ctx); err != nil || after.Source() != input {
		t.Errorf("empty change set: %v, %v", after, err)
	}
	if spans, err := doc.EdgeSpans(ctx, nil); err != nil || len(spans) != 0 {
		t.Errorf("empty path: %v, %v", spans, err)
	}
	if key, err := engine.Segment().Path(ctx, nil, options); err != nil || key != "" {
		t.Errorf("empty field path: %q, %v", key, err)
	}
	view := doc.Checked().Analysis()
	if links, err := view.Select(nil).Successors(ctx, "review"); err != nil || len(links) != 2 {
		t.Fatal(links, err)
	}
	for _, selection := range []graaf.Analysis{view.Select([]int{}), view.Select([]int{0}).Select([]int{1})} {
		if links, err := selection.Successors(ctx, "review"); err != nil || len(links) != 0 {
			t.Fatal(links, err)
		}
	}
}

func TestOnlyOneRevisionCanUseAnArrowAndCheckedDataStaysPrivate(t *testing.T) {
	ctx, engine := t.Context(), reader
	input := string(fixture(t, "publish.graaf"))
	doc, err := engine.ParseDocument(ctx, options.Document, input, options)
	if err != nil {
		t.Fatal(err)
	}
	copy := doc.Checked().Graph()
	copy.Edges[0].To = "missing"
	*copy.Nodes[1].Label = "changed"
	copy.Nodes[1].Kind.Data[1] = 'x'
	checked, spans, err := engine.FromStrWithSpans(ctx, input, options)
	if err != nil || !reflect.DeepEqual(doc.Locations(), spans) || !reflect.DeepEqual(checked.Graph(), doc.Checked().Graph()) {
		t.Fatal(err, doc.Checked().Graph())
	}
	arrow, err := doc.Edge(0)
	if err != nil {
		t.Fatal(err)
	}
	other, err := engine.ParseDocument(ctx, options.Document, input, options)
	if err != nil {
		t.Fatal(err)
	}
	var failure *graaf.Error
	if err := other.Edit().Disconnect(arrow); !errors.As(err, &failure) || failure.Path != "edges[0]" || failure.Document != options.Document {
		t.Fatal(err)
	}
	view := checked.Analysis().SelectFunc(func(e graaf.Edge) bool { return e.On == "pass" })
	if links, err := view.Successors(ctx, "review"); err != nil || len(links) != 1 || links[0].Node != "publish" {
		t.Fatal(links, err)
	}
	if _, err := checked.Analysis().Select([]int{99}).Cycle(ctx); !errors.As(err, &failure) || failure.Path != "selection[0]" || failure.Document != options.Document {
		t.Fatal(err)
	}
	fromFile, err := engine.FromFile(ctx, "testdata/publish.graaf", options)
	if err != nil || !reflect.DeepEqual(checked.Graph(), fromFile.Graph()) {
		t.Fatal(err)
	}
}

func TestCheckedGraphsSupportConcurrentQueriesAndEditsToCopies(t *testing.T) {
	ctx, engine := t.Context(), reader
	graph, err := engine.FromStr(ctx, string(fixture(t, "publish.graaf")), options)
	if err != nil {
		t.Fatal(err)
	}
	for i := range 5 {
		t.Run(string('a'+rune(i)), func(t *testing.T) {
			t.Parallel()
			raw := graph.Graph()
			raw.Edges[0].To = "missing"
			raw.Nodes[1].Kind.Data[1] = 'x'
			links, err := graph.Analysis().Successors(t.Context(), "review")
			if err != nil || len(links) != 2 || links[0].Node != "publish" {
				t.Fatal(links, err)
			}
		})
	}
}

func TestWritersReceiveOnlyCheckedGraphsAndPathsKeepLiteralKeys(t *testing.T) {
	ctx := t.Context()
	checked, err := reader.FromStrAt(ctx, options.Document, string(fixture(t, "publish.graaf")), options)
	if err != nil {
		t.Fatal(err)
	}
	var writer strings.Builder
	if err := reader.ToWriter(ctx, &writer, checked.Graph(), options); err != nil {
		t.Fatal(err)
	}
	again, err := reader.FromStr(ctx, writer.String(), options)
	if err != nil || !reflect.DeepEqual(checked.Graph(), again.Graph()) {
		t.Fatal(err)
	}
	field := graaf.Key("owner.name")
	key, err := field.Push(ctx, reader, "nodes[0]", options)
	if err != nil || key != `nodes[0]["owner.name"]` {
		t.Fatal(key, err)
	}
	if yes, err := field.Ends(ctx, reader, key, options); err != nil || !yes {
		t.Fatal(err, yes)
	}
	if values, err := reader.RequirementsFromStr(ctx, "review.pass", options); err != nil || len(values) != 1 || values[0].Port() != "pass" {
		t.Fatal(err, values)
	}
	writer.Reset()
	graph := checked.Graph()
	graph.Edges[0].To = "missing"
	var failure *graaf.Error
	if err := reader.ToWriter(ctx, &writer, graph, options); !errors.As(err, &failure) || failure.Path != "edges[0].to" || writer.Len() != 0 {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(slices.Collect(checked.NodeIndices()), []int{0, 1, 2}) || !reflect.DeepEqual(slices.Collect(checked.EdgeIndices()), []int{0, 1}) {
		t.Fatal("wrong positions")
	}
	outgoing, err := checked.Outgoing(ctx, 0)
	if err != nil {
		t.Fatal(err)
	}
	for target, edge := range outgoing {
		if target < 1 || target > 2 || !reflect.DeepEqual(edge, checked.Graph().Edges[target-1]) {
			t.Fatal(target, edge)
		}
	}
}

func TestReferenceUsesPublicReceiversAndArgumentCounts(t *testing.T) {
	readme, err := os.ReadFile("README.md")
	if err != nil {
		t.Fatal(err)
	}
	owners := map[string]any{
		"schema": (*graaf.Schema)(nil),
		"engine": reader, "engine.Format()": reader.Format(), "engine.Diff()": reader.Diff(),
		"engine.Segment()": reader.Segment(), "engine.Schemars()": reader.Schemars(), "engine.Schema()": reader.Schema(),
		"checked": (*graaf.Checked)(nil), "view": graaf.Analysis{}, "path": graaf.Path{},
		"doc": (*graaf.Document)(nil), "edit": (*graaf.Edit)(nil), "preview": graaf.Preview{},
		"syntax": graaf.Syntax{}, "tree": graaf.Reachability{}, "segment": graaf.Segment{},
		"fact": graaf.Requirement(""), "info": graaf.SchemaInfo{}, "fields": graaf.FieldSet{},
		"variant": graaf.EdgeVariant{}, "declaration": graaf.Declaration{},
		"comparison": graaf.Comparison{}, "policy": graaf.Policy{},
	}
	for line := range strings.SplitSeq(string(readme), "\n") {
		if !strings.HasPrefix(line, "| `") {
			continue
		}
		call := strings.Split(line, "`")[3]
		pos := strings.LastIndex(call, ".")
		owner := reflect.TypeOf(owners[call[:pos]])
		name, args, isMethod := strings.Cut(call[pos+1:], "(")
		if owner == nil {
			t.Errorf("unknown receiver in %s", call)
			continue
		}
		if !isMethod {
			if _, ok := owner.FieldByName(name); !ok {
				t.Errorf("missing field %s", call)
			}
			continue
		}
		method, found := owner.MethodByName(name)
		if !found {
			t.Errorf("missing method %s", call)
			continue
		}
		count := 0
		if args != ")" {
			count = strings.Count(args, ",") + 1
		}
		if got := method.Type.NumIn() - 1; count != got {
			t.Errorf("%s documents %d arguments, method takes %d", call, count, got)
		}
	}
}

func TestDetachedValuesReturnDiagnostics(t *testing.T) {
	ctx := context.Background()
	_, err := (graaf.SchemaInfo{}).SuggestEdges(ctx, nil, nil)
	var diagnostic *graaf.Error
	if !errors.As(err, &diagnostic) || diagnostic.Document == "" || diagnostic.Path == "" {
		t.Errorf("detached schema: %v", err)
	}
	_, err = (graaf.Analysis{}).Select([]int{0}).Cycle(ctx)
	if !errors.As(err, &diagnostic) || diagnostic.Path != "graph" {
		t.Errorf("detached view: %v", err)
	}
	_, nodeErr := new(graaf.Checked).NodeAt(ctx, 0)
	_, spanErr := new(graaf.Document).EdgeSpans(ctx, []int{0})
	for _, err := range []error{nodeErr, spanErr} {
		if !errors.As(err, &diagnostic) || diagnostic.Document != "<memory>" || diagnostic.Path != "graph" {
			t.Errorf("detached lookup: %v", err)
		}
	}
}

func TestKindsHaveDistinctTypesThatSurviveTheReader(t *testing.T) {
	ctx := context.Background()
	opts := graaf.Options{Schema: graaf.SchemaNameMultigraph}
	checked, err := reader.FromStr(ctx, "Multigraph { a: Node a -link-> a }", opts)
	if err != nil {
		t.Fatal(err)
	}
	edge := checked.Graph().Edges[0]
	if edge.On != graaf.RelationLink {
		t.Fatal(edge)
	}
	for _, value := range []any{edge.On, graaf.EdgeRoleOutcome, graaf.ClaimKindArrival, graaf.ExpectedKindNodeKind, graaf.VerdictStatusProven, opts.Schema} {
		if reflect.TypeOf(value).PkgPath() == "" {
			t.Errorf("%v lost its domain type", value)
		}
	}
}
