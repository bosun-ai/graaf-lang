import grammar from "@bosun-ai/graaf-lang/textmate" with { type: "json" };
const scope: string = grammar.scopeName;
import { schemaFor, schemas, fromStr, toString, expected, type Graph, type Options } from "@bosun-ai/graaf-lang";

const options: Options = {schema: "Dag", document: "example.graaf"};
const graph: Graph = fromStr("Dag { entry: a a: Node }", options).graph();
const formatted: string = toString(graph, options);
const hint = expected(formatted, options);
if (hint?.kind === "fieldType") {
    const declaration = schemaFor().fields.resolve(hint.field)?.declaration;
    if (declaration) [declaration.type, declaration.required, declaration.default].map(key => key.length);
}
if (hint?.kind === "requirement") hint.nodes.map(id => id.length);

// @ts-expect-error A route-only label is not an arbitrary string.
graph.edges.push({from: "a", to: "b", on: "typo"});
// @ts-expect-error The package only exposes registered host types.
fromStr(formatted, {schema:"DeliberateTypo"});

if (hint?.kind === "edgeKind") hint.names.map(name => name.length);
const roles: ("outcome" | "route" | "relation")[] = schemaFor().ports.map(edge => edge.role);

const net = fromStr("Multigraph { a: Node }", {schema:"Multigraph"}).graph();
toString(net, {schema:"Multigraph"});
// @ts-expect-error Structural graphs have no start vertex.
net.entry;
// @ts-expect-error Structural links cannot route by outcome.
net.edges.push({from: "a", to: "a", on: "pass"});

// A schema chosen at run time must work without a cast or a second dispatch.
for (const selected of schemas()) {
    const value = fromStr(formatted, {schema: selected}).graph();
    toString(value, {schema: selected});
    // @ts-expect-error The selected graph may be structural.
    value.entry;
}

// @ts-expect-error A structural document needs an explicit schema.
toString(net);
// @ts-expect-error A structural graph cannot be printed with a route schema.
toString(net, {schema: "Dag"});
// @ts-expect-error A route graph cannot be printed as a structural graph.
toString(graph, {schema: "Multigraph"});

import * as graaf from "@bosun-ai/graaf-lang";
// A type parameter alone cannot select a schema in the Rust reader.
const structural: Options<"Multigraph"> = {schema: "Multigraph"};
const network: graaf.Checked<"Multigraph"> = fromStr("Multigraph {}", structural);
// @ts-expect-error The schema must be present at runtime.
fromStr<"Multigraph">(formatted);
// @ts-expect-error A document path cannot select a schema.
graaf.Document.parse<"Multigraph">("wrong.graaf", formatted, {document: "wrong.graaf"});
// @ts-expect-error A structural reader must receive a structural schema.
const missing: Options<"Multigraph"> = {document: "wrong.graaf"};
// @ts-expect-error A return annotation must not change the default schema.
const wrong: graaf.Checked<"Multigraph"> = fromStr(formatted);
// @ts-expect-error All source readers need the same schema option.
graaf.fromStrWithSpans<"Multigraph">(formatted);
// @ts-expect-error The syntax reader cannot assume a schema either.
graaf.format.withSyntax<"Multigraph">(formatted);
// @ts-expect-error File reads also default to Graph.
graaf.fromFile<"Multigraph">("wrong.graaf");

const [checked, locations] = graaf.fromStrWithSpans(formatted, options);
const span: graaf.Span = locations["nodes[0].id"];
checked.analysis().prove({kind: "arrival", at: "a", requires: graaf.Requirement.new("id", "pass")});
const proof = checked.analysis().prove({kind: "reachable", from: "a", to: "a"});
if (proof.status === "proven" && proof.evidence.kind === "path") {
    proof.evidence.path.nodes.map(node => node.toUpperCase());
}
if (proof.status === "counterexample") {
    proof.trace.path.edges.map(index => index + 1);
    proof.trace.path.edgeSpans(graaf.Document.parse("graph.graaf", formatted, options));
}
const result: graaf.diff.Comparison = graaf.diff.compare(checked, checked, {claims: [{kind: "acyclic"}]});
for (const change of result.changes()) {
    if (change.change === "edge" && change.operation === "added") change.index.toFixed();
}
const doc = graaf.Document.parse("network.graaf", formatted, {schema: "Multigraph"});
// @ts-expect-error Arrival claims always identify the required result.
checked.analysis().prove({kind: "arrival", at: "a"});
// @ts-expect-error A number alone has no revision.
doc.edit().disconnect(2);
// @ts-expect-error A structural edit cannot introduce an outcome.
doc.edit().connect({from: "a", to: "b", on: "fail"});
// @ts-expect-error The package has no free-standing proof function.
graaf.prove;
// @ts-expect-error Unchecked graph data has no analysis.
graph.analysis();
// @ts-expect-error Transport helpers are internal.
graaf.call;

declare const compact: graaf.Declaration;
const reserved: boolean = compact.isReserved("type");

const checkedFact = graaf.Requirement.new("review", "pass");
const checkedPath = [new graaf.Segment("nodes"), 0, "label"];
graph.nodes[0].requires = checkedFact;
graph.nodes[0].requires = [checkedFact, "other.pass"];
graaf.Segment.path(checkedPath);
graaf.Document.parse("graph.graaf", formatted, options).edit().set(checkedPath, "Release");
// @ts-expect-error Unchecked constructors cannot expose analysis on arbitrary data.
new graaf.Checked(graph, options);
// @ts-expect-error The native request operation is private.
checked.analysis().query("schemas");

const library = await graaf.Schema.load("library.schema.graaf");
const definition: graaf.SchemaDefinition = library.definition;
definition.kinds.push({name: "Page", definition: {Node: "u32"}});
// @ts-expect-error Schema definitions also have a typed scalar vocabulary.
definition.kinds.push({name: "Page", definition: {Node: "typo"}});
const book: graaf.GraphInstance = library.parse("book.graaf", "Library {}");
const chapter: graaf.SchemaDocument = graaf.Document.parse("chapter.graaf", "Library {}", {schema: library});
const location: graaf.Span = chapter.locations()["nodes[0].id"];
// @ts-expect-error Project schemas do not grant editing through a registered host.
chapter.edit();

const [revised, declarations] = graaf.Schema.fromStrWithSpans("new.graaf", library.toString());
const changes: graaf.diff.SchemaComparison = graaf.diff.compareSchemas(
    library, revised, [{document: "book.graaf", source: "Library {}"}],
);
for (const change of changes.changes) {
    if (change.change === "updated") {
        const range: graaf.Span = declarations[change.after.path];
    }
}
// @ts-expect-error Each input needs its own document path.
graaf.diff.compareSchemas(library, revised, [{source: "Library {}"}]);
