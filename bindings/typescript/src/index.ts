import { request } from "./native.js";

export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
export type Span = readonly [number, number];
export type SchemaName = "Graph" | "Dag";

export interface Options {
    /** Select a trusted host type independently of the source text. */
    schema?: SchemaName;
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
    requires?: string;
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

interface Variant {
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

export interface Schema {
    name: SchemaName;
    entry: string;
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
    requires: string;
    default_port: string;
    rules: { reachable: boolean; acyclic: boolean; unique_edges: boolean; edge_rule: string | null };
    header: string[];
    footer: string[];
    parameters: string[];
}

export type Hint =
    | { kind: "nodeKind" | "port" | "parameterType" }
    | { kind: "edgeKind"; names: string[] }
    | { kind: "outcome"; names?: string[] }
    | { kind: "requirement"; nodes: string[] };

interface Diagnostic {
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

    constructor(failure: Diagnostic) {
        super(`${failure.document}: ${failure.path}: ${failure.message}`);
        this.name = "GraafError";
        this.document = failure.document;
        this.path = failure.path;
        this.span = failure.span;
        this.route = failure.route;
    }
}

function exactNumber(_key: string, value: unknown): unknown {
    if (typeof value === "number" &&
        (!Number.isFinite(value) || (Number.isInteger(value) && !Number.isSafeInteger(value)))) {
        throw new RangeError("expected a finite number in the safe integer range");
    }
    return value;
}

function call<T>(op: string, options: Options, data: {source?: string; graph?: Graph} = {}): T {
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
export function parse(source: string, options: Options = {}): Graph {
    return call("parse", options, {source});
}

/** Check the edited graph before producing a document. */
export function format(graph: Graph, options: Options = {}): string {
    return call("format", options, {graph});
}

export function schemas(): SchemaName[] {
    return call("schemas", {});
}

export function schema(name: SchemaName = "Graph"): Schema {
    return call("schema", {schema: name});
}

/** Describe the identifier that can occur at the cursor. */
export function expected(prefix: string, options: Options = {}): Hint | null {
    return call("expected", options, {source: prefix});
}
