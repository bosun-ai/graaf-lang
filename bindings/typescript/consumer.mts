import { schema, parse, format, expected, type Graph, type Options } from "graaf-lang";

const options: Options = {schema: "Dag", document: "example.graaf"};
const graph: Graph = parse("Dag { entry: a a: Node }", options);
const formatted: string = format(graph, options);
const hint = expected(formatted, options);
if (hint?.kind === "requirement") hint.nodes.map(id => id.length);

// @ts-expect-error A route-only label is not an arbitrary string.
graph.edges.push({from: "a", to: "b", on: "typo"});
// @ts-expect-error The package only exposes registered host types.
parse(formatted, {schema:"DeliberateTypo"});

if (hint?.kind === "edgeKind") hint.names.map(name => name.length);
const roles: ("outcome" | "route" | "relation")[] = schema().ports.map(edge => edge.role);
