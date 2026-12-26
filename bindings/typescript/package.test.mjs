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
    assert.deepEqual(schemas(), ["Graph", "Dag"]);
    assert.equal(schema("Dag").rules.acyclic, true);
    assert.equal(schema().rules.acyclic, false);
    assert.deepEqual(expected("Dag { entry: a a: Node b: Node requires a.", options), {kind:"outcome"});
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
