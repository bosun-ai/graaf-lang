import * as graaf from "graaf-lang";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { expected, format, GraafError, parse, schema, schemas } from "graaf-lang";

const source = readFileSync(new URL("../fixtures/publish.graaf", import.meta.url), "utf8");
const fixture = JSON.parse(readFileSync(new URL("../fixtures/publish.json", import.meta.url), "utf8"));
const options = { schema: "Dag", document: "paths/ship.graaf" };

test("the npm package checks and round-trips the shared fixture", () => {
    const graph = parse(source, options);
    assert.deepEqual(graph, fixture);
    assert.deepEqual(parse(format(graph, options), options), graph);
    assert.deepEqual(schemas(), ["Graph", "Dag", "Multigraph"]);
    assert.equal(schema("Dag").rules.acyclic, true);
    assert.deepEqual(schema("Dag").fields, {});
    assert.equal(schema().rules.acyclic, false);
    assert.deepEqual(expected("Dag { entry: a a: Node b: Node requires a.", options), {kind:"outcome"});
    assert.deepEqual(expected("Dag { check: ", options), {kind:"nodeKind", field:"check"});
    assert.deepEqual(expected("Dag { node check: ", options), {kind:"nodeKind"});
    assert.deepEqual(expected("Graph { a: Data { first: 1 sec"), {kind:"key",path:"nodes[0].kind.Data",excluded:["first"]});
    assert.deepEqual(expected("Graph { a: Data { first: "), {kind:"value",path:"nodes[0].kind.Data.first"});
    assert.equal(expected('Graph { a: Data("'), null);
});

test("path and route survive a non-ASCII prefix", () => {
    const broken = source.replace("Publish", "🚀").replace("-> explain", "-> explain -> publish");
    assert.throws(() => parse(broken, options), error => {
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
    const graph = parse(source, options);
    graph.edges[1].to = "missing";
    assert.throws(() => format(graph, options), {name:"GraafError", document:options.document, path:"edges[1].to"});
    assert.throws(() => parse("Graph { entry: x x: Data(9007199254740993) }"), GraafError);
    assert.throws(() => format({...fixture, meta:{weight:Infinity}}, options), GraafError);
});

test("the host selects the schema", () => {
    const cycle = "Graph { entry: id id: Node id -> id }";
    assert.equal(parse(cycle).entry, "id");
    assert.throws(() => parse(cycle, options), GraafError);
    assert.throws(() => parse(cycle.replace("Graph","Dag"), options), GraafError);
});

test("named arrows and editor hints share the Rust vocabulary", () => {
    assert.deepEqual(schema().ports.map(p => p.role), ["outcome","outcome","route"]);
    assert.deepEqual(expected("Graph { a: Node a -fa"), {kind:"edgeKind",names:["pass","fail","fallback"]});
    const old = parse("Graph { entry: a a: Node b: Node c: Node a.pass -> b.fail -> c }");
    assert.ok(format(old).includes("a -pass-> b -fail-> c"));
});

test("structural and execution hosts share the same installed reader", () => {
    const read = (file) => readFileSync(new URL("../fixtures/" + file, import.meta.url), "utf8");
    const shape = {schema:"Multigraph"};
    const net = parse(read("network.graaf"), shape);
    assert.deepEqual(net, JSON.parse(read("network.json")));
    assert.deepEqual(parse(format(net, shape), shape), net);
    assert.equal(schema("Multigraph").entry, null);
    const dag = parse(read("required.graaf"), options);
    assert.deepEqual(dag.nodes[2].requires, ["a.pass","b.fail"]);
    assert.deepEqual(parse(format(dag, options), options), dag);
    assert.throws(() => parse("Dag { entry: a a: Node b: Node a -> b a -fail-> b }", options), error => {
        assert.equal(error.conflict.path,"edges[0].to");
        assert.notDeepEqual(error.conflict.span,error.span);
        return true;
    });
});

test("the installed API preserves edge positions and proof evidence", () => {
    const doc = graaf.parseWithSpans(source, options);
    const graph = graaf.check(doc.graph, options);
    assert.deepEqual(graph, fixture);
    assert.equal(graaf.jsonSchema("Dag")["x-graaf"].rules.acyclic, true);
    assert.deepEqual(graaf.suggestEdges(options), schema("Dag").ports);
    assert.deepEqual(graaf.outcomes(graph, options), [["pass"], ["fail"]]);
    assert.ok(graaf.indexBytes(graph, options) > 0);
    assert.equal(graaf.nodeAt(graph, 1, options), "publish");
    assert.equal(graaf.nodeIndex(graph, "publish", options), 1);
    assert.deepEqual(graaf.successors(graph, "review", options)[1], {node: "explain", edge: 1});
    assert.deepEqual(graaf.predecessors(graph, "publish", options), [{node: "review", edge: 0}]);
    assert.deepEqual(graaf.reachableFrom(graph, "review", options), ["review", "publish", "explain"]);
    const path = graaf.shortestPath(graph, "review", "publish", options);
    assert.deepEqual(graaf.simplePaths(graph, "review", "publish", 1, 1, options), [path]);
    assert.equal(graaf.shortestPath(graph, "review", "publish", {...options, selection: []}), null);
    assert.deepEqual(graaf.edgeSpans(source, path.edges, options), [doc.locations["edges[0]"]]);
    assert.ok(graaf.dominates(graph, "review", "review", "publish", options));
    assert.deepEqual(graaf.backEdges(graph, "review", options), []);
    assert.equal(graaf.cycle(graph, options), null);
    assert.equal(graaf.topologicalOrder(graph, options).order[0], "review");
    assert.equal(graaf.stronglyConnectedComponents(graph, options).length, 3);

    const tree = graaf.reachabilityFrom(graph, "review", options);
    assert.ok(graaf.verifyReachability(graph, "review", tree, options));
    assert.equal(graaf.verifyReachability(graph, "review", {tree_edges: [1, 1]}, options), false);
    const claim = {kind: "arrival", at: "publish", requires: graaf.requirement("review", "pass")};
    assert.deepEqual(graaf.prove(graph, claim, options).evidence.trace.outcomes, ["pass"]);
    assert.equal(graaf.prove(graph, claim, {...options, selection: [0]}).status, "unsupported");
});

test("edit, preview and comparison keep the same node identity", () => {
    const text = "// 🚀\r\n" + source;
    assert.equal(graaf.fieldPath(["nodes", 1, "x.y"]), 'nodes[1]["x.y"]');
    const changed = graaf.edit(text, [{op: "set", path: ["nodes", 1, "label"], value: "Ship"}], options);
    const after = parse(changed, options);
    assert.equal(changed, text.replace("Publish", "Ship"));
    assert.deepEqual(graaf.preview(text, after, options), {source: changed, is_rewrite: false});
    const report = graaf.compare(fixture, after, {...options, claims: [{kind: "acyclic"}]});
    assert.equal(report.policies[0].after.status, "proven");
    assert.deepEqual(graaf.compareBy(fixture, after, "/id", options).changes, report.changes);
});

test("editors can locate tokens and print fragments with the selected vocabulary", () => {
    const doc = graaf.parseWithSpans(source, options);
    const bytes = Buffer.from(source);
    assert.equal(bytes.subarray(...doc.arrows[0]).toString(), "-pass->");
    const start = doc.locations["nodes[1].label"][0];
    const token = graaf.syntaxAt(source, start, options);
    assert.equal(bytes.subarray(...token.key).toString(), "label");
    assert.equal(graaf.nodeText(doc.graph.nodes[0], options), "review: Node");
    assert.equal(graaf.edgeText(doc.graph.edges[1], options), "review -fail-> explain");
    assert.equal(graaf.dataText("🚀"), '"🚀"');
    assert.equal(graaf.dataText(null), "null");
    assert.equal(graaf.isIdentifier("release-2"), true);
    assert.equal(graaf.resolveField("limits", options), null);
    assert.throws(() => graaf.isReserved("bad", "type", options), {path: "field"});
    assert.equal(graaf.supportsDot("link", {schema: "Multigraph"}), false);
    assert.equal(graaf.checkEndpoints("pass", "Node", "Data", options).role, "outcome");
    assert.deepEqual(graaf.requirementParts("review.pass"), {node: "review", outcome: "pass"});
});
