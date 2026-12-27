import { schema, schemas, parse, format, expected, type Graph, type Options } from "graaf-lang";

const options: Options = {schema: "Dag", document: "example.graaf"};
const graph: Graph = parse("Dag { entry: a a: Node }", options);
const formatted: string = format(graph, options);
const hint = expected(formatted, options);
if (hint?.kind === "fieldType") {
    const declaration = schema().fields[hint.field];
    if (declaration) [declaration.type, declaration.required, declaration.default].map(key => key.length);
}
if (hint?.kind === "requirement") hint.nodes.map(id => id.length);

// @ts-expect-error A route-only label is not an arbitrary string.
graph.edges.push({from: "a", to: "b", on: "typo"});
// @ts-expect-error The package only exposes registered host types.
parse(formatted, {schema:"DeliberateTypo"});

if (hint?.kind === "edgeKind") hint.names.map(name => name.length);
const roles: ("outcome" | "route" | "relation")[] = schema().ports.map(edge => edge.role);

const net = parse("Multigraph { a: Node }", {schema:"Multigraph"});
format(net, {schema:"Multigraph"});
// @ts-expect-error Structural graphs have no start vertex.
net.entry;
// @ts-expect-error Structural links cannot route by outcome.
net.edges.push({from: "a", to: "a", on: "pass"});

// A schema chosen at run time must work without a cast or a second dispatch.
for (const selected of schemas()) {
    const value = parse(formatted, {schema: selected});
    format(value, {schema: selected});
    // @ts-expect-error The selected graph may be structural.
    value.entry;
}

// @ts-expect-error A structural document needs an explicit schema.
format(net);
// @ts-expect-error A structural graph cannot be printed with a route schema.
format(net, {schema: "Dag"});
// @ts-expect-error A route graph cannot be printed as a structural graph.
format(graph, {schema: "Multigraph"});
