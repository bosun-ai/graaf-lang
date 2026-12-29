import { request } from "./native.js";

export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
export type Span = readonly [number, number];
type RouteSchema = "Graph" | "Dag";
export type SchemaName = RouteSchema | "Multigraph";

export interface Options<S extends SchemaName = RouteSchema> {
    /** Select a trusted host type independently of the source text. */
    schema?: S;
    /** Source path used in diagnostics. No file is opened. */
    document?: string;
}

interface Metadata {
    label?: string;
    meta?: Record<string, Json>;
}

export interface Node extends Metadata {
    id: string;
    kind: "Node" | { Data: Json };
    requires?: string | [string, ...string[]];
}

export interface Edge extends Metadata {
    from: string;
    to: string;
    on?: "pass" | "fail" | "fallback";
}

export interface Graph {
    entry: string;
    nodes: Node[];
    edges: Edge[];
    meta?: Record<string, Json>;
}

export interface Multigraph {
    nodes: Omit<Node, "requires">[];
    edges: (Omit<Edge, "on"> & { on?: "link" })[];
    meta?: Record<string, Json>;
}

type Selected<S extends SchemaName> = Options<S> & { schema: S };
type GraphFor<S extends SchemaName> = S extends "Multigraph" ? Multigraph : Graph;

interface Variant {
    description?: string;
    aliases?: string[];
    payload: "unit" | "newtype" | "record";
    name: string;
    field: string;
    unit: boolean;
    route_only?: boolean;
}

export interface EdgeVariant extends Variant {
    role: "relation" | "route" | "outcome";
    payload: "unit" | "newtype" | "record";
    from: string[];
    to: string[];
}

export interface Declaration {
    type: string;
    required: string;
    default: string;
}

export interface Schema {
    name: SchemaName;
    entry: string | null;
    nodes: string;
    edges: string;
    id: string;
    action: string;
    kinds: Variant[];
    from: string;
    to: string;
    port: string;
    ports: EdgeVariant[];
    kind_required: boolean;
    requires?: string;
    default_port: string;
    rules: { reachable: boolean; acyclic: boolean; unique_edges: boolean; edge_rule: string | null; edge_key?: string; outcome_rule?: string };
    header: string[];
    footer: string[];
    fields: Record<string, Declaration>;
}

export type Hint =
    | { kind: "nodeKind"; field?: string }
    | { kind: "port" }
    | { kind: "fieldType"; field: string }
    | { kind: "key"; path: string; excluded: string[] }
    | { kind: "value"; path: string }
    | { kind: "edgeKind"; names: string[] }
    | { kind: "outcome"; names?: string[] }
    | { kind: "requirement"; nodes: string[] };

export interface Conflict { path: string; span: Span | null }

interface Diagnostic {
    conflict?: Conflict;
    document: string;
    path: string;
    message: string;
    span: Span | null;
    route: Span[];
}

/** Exclusive end offsets. Offsets index the UTF-8 bytes of the source. */
export class GraafError extends Error {
    readonly document: string;
    readonly path: string;
    readonly span: Span | null;
    readonly route: readonly Span[];
    readonly conflict: Conflict | undefined;

    constructor(failure: Diagnostic) {
        super(`${failure.document}: ${failure.path}: ${failure.message}`);
        this.name = "GraafError";
        this.document = failure.document;
        this.path = failure.path;
        this.span = failure.span;
        this.route = failure.route;
        this.conflict = failure.conflict;
    }
}

function exactNumber(_key: string, value: unknown): unknown {
    if (typeof value === "number" &&
        (!Number.isFinite(value) || (Number.isInteger(value) && !Number.isSafeInteger(value)))) {
        throw new RangeError("expected a finite number in the safe integer range");
    }
    return value;
}

function call<T>(op: string, options: Options<SchemaName>, data: {source?: string; graph?: Graph | Multigraph} = {}): T {
    const {schema = "Graph", document = "<memory>"} = options;
    let reply: {ok: T} | {error: Diagnostic};
    try {
        const input = JSON.stringify({op, schema, document, ...data}, exactNumber);
        reply = JSON.parse(request(input), exactNumber);
    } catch (error) {
        throw new GraafError({document, path: "$", message: String(error), span: null, route: []});
    }
    if ("error" in reply) throw new GraafError(reply.error);
    return reply.ok;
}

/** Read one graph. The selected schema must agree with the document. */
export function parse<S extends SchemaName>(source: string, options: Selected<S>): GraphFor<S>;
export function parse(source: string, options?: Options): Graph;
export function parse(source: string, options: Options<SchemaName> = {}): Graph | Multigraph {
    return call("parse", options, {source});
}

/** Check the edited graph before producing a document. */
export function format<S extends SchemaName>(graph: NoInfer<GraphFor<S>>, options: Selected<S>): string;
export function format(graph: Graph, options?: Options): string;
export function format(graph: Graph | Multigraph, options: Options<SchemaName> = {}): string {
    return call("format", options, {graph});
}

export function schemas(): SchemaName[] {
    return call("schemas", {});
}

export function schema(name: SchemaName = "Graph"): Schema {
    return call("schema", {schema: name});
}

/** Describe the identifier that can occur at the cursor. */
export function expected(prefix: string, options: Options<SchemaName> = {}): Hint | null {
    return call("expected", options, {source: prefix});
}
