import * as graaf from "@bosun-ai/graaf-lang";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { expected, toString, GraafError, fromStr, schemaFor, schemas } from "@bosun-ai/graaf-lang";

const source = readFileSync(new URL("../fixtures/publish.graaf", import.meta.url), "utf8");
const fixture = JSON.parse(readFileSync(new URL("../fixtures/publish.json", import.meta.url), "utf8"));
const options = { schema: "Dag", document: "paths/ship.graaf" };

test("a schema file supplies typed nodes, exact endpoint pairs and editor hints", async () => {
    const file = new URL("../fixtures/library.schema.graaf", import.meta.url);
    const schema = await graaf.Schema.load(file);
    const text = readFileSync(new URL("../fixtures/library.graaf", import.meta.url), "utf8");
    const graph = schema.parse("library.graaf", text);
    assert.equal(graph.name, "Library");
    assert.deepEqual(graph.outgoing[0], [{node:1, edge:0}]);
    const doc = graaf.Document.parse("library.graaf", text, {schema});
    assert.deepEqual(doc.checked(), graph);
    const where = doc.locations()["edges[0].relation.owns.since"];
    assert.equal(Buffer.from(doc.source()).subarray(...where).toString(), "1968");
    const edited = schema.definition;
    edited.name = "Changed";
    assert.equal(graaf.Schema.fromJsonAt("new.json", edited).name, "Changed");
    assert.equal(schema.name, "Library");
    assert.deepEqual(schema.suggestEdges(), ["owns"]);
    assert.deepEqual(schema.suggestEdges({ sourceKind: "Author", targetKind: "Book" }), ["owns"]);
    assert.deepEqual(schema.suggestEdges({ sourceKind: "Author", targetKind: "Edition" }), []);
    assert.equal(graph.nodes[1].payload.year, 1968);
    assert.equal(graph.edges[1].payload.since, 1971);
    assert.deepEqual(schema.expected(text.split("-> book")[0] + "-> "), {kind:"edgeTarget", nodes:["book"]});
    const copy = graaf.Schema.fromJsonAt("copy.json", JSON.stringify(schema.definition));
    assert.deepEqual(copy.parse("copy.graaf", schema.format("library.graaf", text)), graph);
    assert.equal(graaf.Schema.fromStrAt("copy.schema.graaf", copy.toString()).name, "Library");
    const crossed = text.replace("-> book", "-> first");
    assert.throws(() => schema.parse("bad.graaf", crossed), error => {
        assert.ok(error instanceof GraafError);
        assert.equal(error.document, "bad.graaf");
        assert.equal(error.path, "edges[0].relation");
        assert.equal(Buffer.from(crossed).subarray(...error.span).toString(), "owns");
        return true;
    });
    assert.throws(() => schema.parse("bad.graaf", text.replace("since: 1968", 'since: "1968"')),
        {path: "edges[0].relation.owns.since"});
    assert.throws(() => graaf.Schema.fromStrAt("bad.schema.graaf",
        copy.toString().replace("-> Edition", "-> Typo")), {document:"bad.schema.graaf", path:"relations[1].to"});
});

test("an edited revision keeps its own IDs, positions and syntax for parallel arrows", () => {
    const input = "// café 🚀\r\n" + readFileSync(new URL("../fixtures/network.graaf", import.meta.url), "utf8");
    const parse = text => graaf.Document.parse("net.graaf", text, {schema:"Multigraph"});
    const doc = parse(input);
    const edit = doc.edit();
    edit.rename("app", "application");
    const next = edit.apply();
    assert.equal(doc.checked().nodeAt(0), "app");
    assert.equal(next.checked().nodeAt(0), "application");
    assert.equal(next.checked().nodeAt(3), null);
    const fresh = parse(next.source());
    assert.deepEqual(next.locations(), fresh.locations());
    assert.deepEqual(next.syntax(), fresh.syntax());
    assert.equal(next.hasComments(), true);
    const spans = next.edgeSpans([1, 0, 1]);
    assert.deepEqual(spans, [1, 0, 1].map(i => fresh.locations()[`edges[${i}]`]));
    assert.match(Buffer.from(next.source()).subarray(...spans[0]).toString(), /line: 14/);
    spans[0][0] = 0;
    assert.deepEqual(next.edgeSpans([1])[0], fresh.locations()["edges[1]"]);
    assert.notEqual(spans[2][0], 0);
    for (const index of [-1, false, 0.5, "1", 2 ** 32]) {
        assert.throws(() => next.checked().nodeAt(index), {document:"net.graaf", path:"index"});
        assert.throws(() => next.edgeSpans([0, index]), {document:"net.graaf", path:"edges[1]"});
    }
    assert.throws(() => next.edgeSpans([25]), {document:"net.graaf", path:"edges[25]"});
    assert.throws(() => next.edit().disconnect(doc.edge(0)), GraafError);
    const unnamed = graaf.Document.parse("", source, {schema:"Dag"});
    assert.throws(() => unnamed.edgeSpans([25]), {document:"<memory>", path:"edges[25]"});
});

test("the npm package checks and round-trips the shared fixture", () => {
    const graph = fromStr(source, options).graph();
    assert.deepEqual(graph, fixture);
    assert.deepEqual(fromStr(toString(graph, options), options).graph(), graph);
    assert.deepEqual(schemas(), ["Graph", "Dag", "Multigraph"]);
    assert.equal(schemaFor("Dag").rules.acyclic, true);
    assert.equal(schemaFor("Dag").fields.resolve("unknown"), null);
    assert.equal(schemaFor().rules.acyclic, false);
    assert.deepEqual(expected("Dag { entry: a a: Node b: Node requires a.", options), {kind:"outcome"});
    assert.deepEqual(expected("Dag { check: ", options), {kind:"nodeKind", field:"check"});
    assert.deepEqual(expected("Dag { node check: ", options), {kind:"nodeKind"});
    assert.deepEqual(expected("Graph { a: Data { first: 1 sec"), {kind:"key",path:"nodes[0].kind.Data",excluded:["first"]});
    assert.deepEqual(expected("Graph { a: Data { first: "), {kind:"value",path:"nodes[0].kind.Data.first"});
    assert.equal(expected('Graph { a: Data("'), null);
});

test("path and route survive a non-ASCII prefix", () => {
    const broken = source.replace("Publish", "🚀").replace("-> explain", "-> explain -> publish");
    assert.throws(() => fromStr(broken, options), error => {
        assert.ok(error instanceof GraafError);
        assert.equal(error.document, options.document);
        assert.equal(error.path, "nodes[1].requires");
        assert.match(error.message, /review -fail-> explain -> publish/);
        assert.equal(error.route.length, 2);
        assert.equal(Buffer.from(broken).subarray(...error.span).toString(), "review.pass");
        assert.match(Buffer.from(broken).subarray(...error.route[0]).toString(), /explain/);
        return true;
    });
});

test("format checks edited graphs and numbers cannot silently lose precision", () => {
    const graph = fromStr(source, options).graph();
    graph.edges[1].to = "missing";
    assert.throws(() => toString(graph, options), {name:"GraafError", document:options.document, path:"edges[1].to"});
    assert.throws(() => fromStr("Graph { entry: x x: Data(9007199254740993) }"), GraafError);
    assert.throws(() => toString({...fixture, meta:{weight:Infinity}}, options), GraafError);
});

test("the host selects the schema", () => {
    const cycle = "Graph { entry: id id: Node id -> id }";
    assert.equal(fromStr(cycle).graph().entry, "id");
    assert.throws(() => fromStr(cycle, options), GraafError);
    assert.throws(() => fromStr(cycle.replace("Graph","Dag"), options), GraafError);
});

test("named arrows and editor hints share the Rust vocabulary", () => {
    assert.deepEqual(schemaFor().ports.map(p => p.role), ["outcome","outcome","route"]);
    assert.deepEqual(expected("Graph { a: Node b: Node a -fail-> b"), {kind:"edgeTarget",nodes:["a","b"]});
    assert.deepEqual(expected("Graph { a: Node a -fa"), {kind:"edgeKind",names:["pass","fail","fallback"]});
    const old = fromStr("Graph { entry: a a: Node b: Node c: Node a.pass -> b.fail -> c }").graph();
    assert.ok(toString(old).includes("a -pass-> b -fail-> c"));
});

test("structural and execution hosts share the same installed reader", () => {
    const read = (file) => readFileSync(new URL("../fixtures/" + file, import.meta.url), "utf8");
    const shape = {schema:"Multigraph"};
    const net = fromStr(read("network.graaf"), shape).graph();
    assert.deepEqual(net, JSON.parse(read("network.json")));
    assert.deepEqual(fromStr(toString(net, shape), shape).graph(), net);
    assert.equal(schemaFor("Multigraph").entry, null);
    const dag = fromStr(read("required.graaf"), options).graph();
    assert.deepEqual(dag.nodes[2].requires, ["a.pass","b.fail"]);
    assert.deepEqual(fromStr(toString(dag, options), options).graph(), dag);
    assert.throws(() => fromStr("Dag { entry: a a: Node b: Node a -> b a -fail-> b }", options), error => {
        assert.equal(error.conflict.path,"edges[0].to");
        assert.notDeepEqual(error.conflict.span,error.span);
        return true;
    });
});

test("the installed API preserves edge positions and proof evidence", () => {
    const [checked, locations] = graaf.fromStrWithSpans(source, options);
    const doc = graaf.Document.parse(options.document, source, options);
    const view = checked.analysis();
    assert.deepEqual(doc.checked().graph(), fixture);
    assert.deepEqual(doc.locations(), locations);
    assert.equal(graaf.schemars.schemaFor("Dag")["x-graaf"].rules.acyclic, true);
    assert.deepEqual(schemaFor("Dag").suggestEdges(), schemaFor("Dag").ports);
    assert.deepEqual(checked.outcomes(), [["pass"], ["fail"]]);
    assert.ok(checked.indexBytes() > 0);
    assert.equal(checked.nodeAt(1), "publish");
    assert.equal(view.node("publish"), 1);
    assert.deepEqual(view.successors("review")[1], {node: "explain", edge: 1});
    assert.deepEqual(view.predecessors("publish"), [{node: "review", edge: 0}]);
    assert.deepEqual(view.reachableFrom("review"), ["review", "publish", "explain"]);
    const path = view.shortestPath("review", "publish");
    assert.deepEqual(view.simplePaths("review", "publish", 1, 1), [path]);
    assert.equal(view.select([]).shortestPath("review", "publish"), null);
    assert.deepEqual(view.select([0]).select([1]).successors("review"), []);
    assert.deepEqual(view.select(e => e.on === "pass").successors("review"), [{node: "publish", edge: 0}]);
    assert.deepEqual(path.edgeSpans(doc), [locations["edges[0]"]]);
    assert.deepEqual(path.edgeSpans(doc), doc.edgeSpans(path.edges));
    assert.deepEqual(path.nodes, ["review", "publish"]);
    assert.ok(view.dominates("review", "review", "publish"));
    assert.deepEqual(view.backEdges("review"), []);
    assert.equal(view.cycle(), null);
    assert.equal(view.topologicalOrder().order[0], "review");
    assert.equal(view.stronglyConnectedComponents().length, 3);

    const tree = checked.reachabilityFrom("review");
    assert.ok(tree.verify(checked, "review"));
    assert.equal(new graaf.Reachability([1, 1]).verify(checked, "review"), false);
    const claim = {kind: "arrival", at: "publish", requires: graaf.Requirement.new("review", "pass")};
    assert.deepEqual(view.prove(claim).evidence.trace.outcomes, ["pass"]);
    assert.equal(view.select([0]).prove(claim).status, "unsupported");
});

test("edit, preview and comparison keep the same node identity", () => {
    const text = "// 🚀\r\n" + source;
    assert.equal(graaf.Segment.path(["nodes", 1, "x.y"]), 'nodes[1]["x.y"]');
    const doc = graaf.Document.parse(options.document, text, options);
    assert.ok(doc.hasComments());
    const edit = doc.edit();
    edit.set(["nodes", 1, "label"], "Ship");
    const after = edit.apply();
    assert.equal(after.source(), text.replace("Publish", "Ship"));
    const preview = doc.preview(after.checked().graph());
    assert.equal(preview.source(), after.source());
    assert.equal(preview.isRewrite(), false);
    const report = graaf.diff.compare(doc.checked(), after.checked(), {claims: [{kind: "acyclic"}]});
    assert.equal(report.policies()[0].after.status, "proven");
    assert.equal(report.policies()[0].changed(), false);
    assert.equal(report.isEmpty(), false);
    assert.deepEqual(graaf.diff.compareBy(doc.checked(), after.checked(), "/id").changes(), report.changes());
});

test("edits belong to the document that produced each arrow", () => {
    const doc = graaf.Document.parse(options.document, source, options);
    const same = graaf.Document.parse(options.document, source, options);
    assert.throws(() => same.edit().disconnect(doc.edge(0)), {document: options.document, path:"edges[0]"});
    const checked = graaf.Checked.new(fixture, options);
    const raw = checked.graph();
    raw.edges[0].to = "missing";
    assert.throws(() => graaf.Checked.new(raw, options), {path:"edges[0].to"});
    assert.deepEqual(checked.graph(), fixture);
    assert.deepEqual(graaf.fromStrAt(options.document, source, options).graph(), fixture);
    for (const hidden of ["prove", "compare", "call", "parse", "check", "edit", "syntaxAt"]) {
        assert.equal(hidden in graaf, false, hidden);
    }
});

test("editors can locate tokens and print fragments with the selected vocabulary", () => {
    const [checked, locations, syntax] = graaf.format.withSyntax(source, options);
    const bytes = Buffer.from(source);
    assert.equal(bytes.subarray(...syntax.arrows[0]).toString(), "-pass->");
    const start = locations["nodes[1].label"][0];
    assert.equal(bytes.subarray(...syntax.keyFor(start)).toString(), "label");
    assert.equal(graaf.format.nodeText(checked.graph().nodes[0], options), "review: Node");
    assert.equal(graaf.format.edgeText(checked.graph().edges[1], options), "review -fail-> explain");
    assert.equal(graaf.format.dataText("🚀"), '"🚀"');
    assert.equal(graaf.format.dataText(null), "null");
    assert.equal(graaf.schema.isIdentifier("release-2"), true);
    assert.equal(schemaFor("Dag").fields.resolve("limits"), null);
    assert.equal(schemaFor("Multigraph").ports[0].supportsDot(), false);
    const arrow = schemaFor().ports[0];
    assert.equal(arrow.supportsDot(), true);
    assert.equal(arrow.acceptsSource("Node"), true);
    assert.equal(arrow.acceptsTarget("Data"), true);
    arrow.check("Node", "Data");
    const fact = graaf.Requirement.fromStr("review.pass");
    assert.deepEqual([fact.node(), fact.port()], ["review", "pass"]);
});

test("file reads and checked writes preserve the document and literal keys", async () => {
    const file = new File([source], "ship.graaf");
    const checked = await graaf.fromFile(file, {schema:"Dag"});
    assert.deepEqual(checked.graph(), fixture);
    const local = await graaf.fromFile(new URL("../fixtures/publish.graaf", import.meta.url), options);
    assert.deepEqual(local.graph(), fixture);
    await assert.rejects(() => graaf.fromFile(new File([new Uint8Array([0xff])], "bad.graaf")),
        {name:"GraafError", document:"bad.graaf", path:"$"});
    let text = "";
    const target = {write: chunk => { text += chunk; }};
    await graaf.toWriter(target, checked.graph(), options);
    assert.deepEqual(fromStr(text, options).graph(), fixture);
    const segment = new graaf.Segment("owner.name");
    const key = segment.push("nodes[0]");
    assert.equal(key, 'nodes[0]["owner.name"]');
    assert.ok(segment.ends(key));
    assert.equal(graaf.Requirements.fromStr("review.pass"), "review.pass");
    const before = text;
    const bad = checked.graph();
    bad.edges[0].to = "missing";
    await assert.rejects(() => graaf.toWriter(target, bad, options), {path:"edges[0].to"});
    assert.equal(text, before);
    assert.deepEqual([...checked.nodeIndices()], [0,1,2]);
    assert.deepEqual([...checked.edgeIndices()], [0,1]);
    assert.deepEqual(checked.outgoing(0), fixture.edges.map((edge, i) => [i + 1, edge]));
    assert.deepEqual(checked.linksFrom(0), [{node:1, edge:0}, {node:2, edge:1}]);
});

test("reference calls resolve on the documented owners in the package", () => {
    const schema = graaf.schemaFor();
    const owners = {
        graaf, info: schema, fields: schema.fields, variant: schema.ports[0],
        schema: graaf.Schema.fromStrAt("map.schema.graaf", 'Schema { name: "Map" Town: Unit }'),
        checked: graaf.Checked.prototype, view: graaf.Analysis.prototype, path: graaf.Path.prototype,
        doc: graaf.Document.prototype, edit: graaf.Edit.prototype, preview: graaf.Preview.prototype,
        syntax: graaf.format.Syntax.prototype, tree: graaf.Reachability.prototype,
        segment: graaf.Segment.prototype, fact: graaf.Requirement.prototype,
        comparison: graaf.diff.Comparison.prototype, policy: graaf.diff.Policy.prototype,
    };
    const readme = readFileSync(new URL("./README.md", import.meta.url), "utf8");
    const calls = [...readme.matchAll(/^\| `[^`]+` \| `([^`]+)`/gm)].map(match => match[1]);
    assert.ok(calls.includes("view.prove(claim)"));
    assert.ok(calls.includes("schema.definition"));
    for (const call of calls) {
        const [path, args] = call.replace(/^await /, "").replace(/\)$/, "").split("(");
        // Only a custom host has compact declarations. consumer.mts checks this interface.
        if (path === "declaration.isReserved") continue;
        const member = path.split(".").reduce((o, name) => o?.[name], owners);
        if (args === undefined) {
            assert.notEqual(member, undefined, call);
            assert.notEqual(typeof member, "function", call);
            continue;
        }
        assert.equal(typeof member, "function", call);
        assert.ok(member.length <= (args ? args.split(", ").length : 0), call);
        assert.doesNotMatch(call, /[*=]/);
    }
});

test("checked inputs and literal path parts work together without exposing request helpers", () => {
    const doc = graaf.Document.parse(options.document, source, options);
    const key = new graaf.Segment("label");
    const path = ["nodes", 1, key];
    assert.equal(graaf.Segment.path(path), "nodes[1].label");
    const edit = doc.edit();
    edit.set(path, "Ship");
    assert.equal(edit.apply().checked().graph().nodes[1].label, "Ship");

    const graph = doc.checked().graph();
    const requires = graaf.Requirement.new("review", "pass");
    graph.nodes[1].requires = requires;
    assert.deepEqual(graaf.Checked.new(graph, options).graph(), fixture);
    const step = doc.edit();
    step.insert({id:"next", kind:"Node", requires});
    step.connect({from:"publish", to:"next"});
    assert.equal(step.apply().checked().graph().nodes.at(-1).requires, "review.pass");

    assert.equal("query" in doc.checked().analysis(), false);
    assert.equal("push" in edit, false);
    assert.equal("index" in edit, false);
    assert.equal("options" in doc.syntax(), false);
    assert.throws(() => new graaf.Checked(graph, options), TypeError);
    assert.throws(() => new graaf.Document(source, options, {graph}), TypeError);
});

test("unsafe integers keep their field and UTF-8 location when reading project data", () => {
    const schema = graaf.Schema.fromStrAt("counter.schema.graaf", `Schema {
        name: "Counter"
        Reading: Record { "peak.N": "u64" }
        Count: Node("i64")
        Reading -edge("next")-> Count { value: "i64" }
        Count -edge("back")-> Reading { fields: { n: "u64" } }
    }`);
    const source = `Counter {
        // 📊
        a: Reading { "peak.N": 12 }
        b: Count(-34)
        a -next(-56)-> b -back { n: 78 }-> a
    }`;
    const file = "counter.graaf";
    for (const [value, unsafe, path] of [
        ["12", "9007199254740993", 'nodes[0].kind.Reading["peak.N"]'],
        ["-34", "-9007199254740992", "nodes[1].kind.Count"],
        ["-56", "-9223372036854775808", "edges[0].relation.next"],
        ["78", "18446744073709551615", "edges[1].relation.back.n"],
    ]) {
        const input = source.replace(value, unsafe);
        for (const read of [
            () => schema.parse(file, input),
            () => schema.parseWithSpans(file, input),
            () => graaf.Document.parse(file, input, {schema}),
        ]) {
            assert.throws(read, error => {
                assert.ok(error instanceof GraafError);
                assert.equal(error.document, file);
                assert.equal(error.path, path);
                assert.equal(Buffer.from(input).subarray(...error.span).toString(), unsafe);
                assert.match(error.message, /safe integer/);
                return true;
            });
        }
        assert.ok(schema.format(file, input).includes(unsafe));
    }
    const graph = schema.parse(file, source.replace("12", "9007199254740991").replace("-34", "-9007199254740991"));
    assert.equal(graph.nodes[0].payload["peak.N"], Number.MAX_SAFE_INTEGER);
    assert.equal(graph.nodes[1].payload, Number.MIN_SAFE_INTEGER);
    const both = source.replace("12", "9007199254740993").replace("-34", "-9007199254740992");
    assert.throws(() => schema.parse(file, both), {path: 'nodes[0].kind.Reading["peak.N"]'});
});

test("the changed field and a rejected book both point to the original bytes", () => {
    const contract = readFileSync(new URL("../fixtures/library.schema.graaf", import.meta.url), "utf8");
    const book = readFileSync(new URL("../fixtures/library.graaf", import.meta.url), "utf8").replace("Le Guin", "Lé Guin");
    const narrow = contract.replace('year: "u32"', 'year: "u8"');
    const before = graaf.Schema.fromStrAt("old.graaf", contract);
    const [after, locations] = graaf.Schema.fromStrWithSpans("new.graaf", narrow);
    const report = graaf.diff.compareSchemas(before, after, [
        {document: "short.graaf", source: book.replace("year: 1968", "year: 68")},
        {document: "book.graaf", source: book}
    ]);
    const [change] = report.changes;
    assert.equal(change.subject, "Book");
    assert.equal(change.after.path, "kinds[1].definition.Record.year");
    assert.equal(Buffer.from(narrow).subarray(...locations[change.after.path]).toString(), '"u8"');
    const [short, original] = report.documents;
    assert.deepEqual(short, {document: "short.graaf"});
    assert.equal(original.before, undefined);
    assert.equal(original.after.path, "nodes[1].kind.Book.year");
    assert.equal(Buffer.from(book).subarray(...original.after.span).toString(), "1968");
});
