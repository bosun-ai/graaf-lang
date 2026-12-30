import * as api from "./codegen/api.js";
import type { EdgeFor, GraphFor, Options, ReadArgs, SchemaName } from "./codegen/api.js";
import type { Document } from "./document.js";
import { call, failure, isPosition } from "./runtime.js";

export type Context<S extends SchemaName> = { readonly schema: S; readonly document: string };
export function context<S extends SchemaName>(...args: ReadArgs<S>): Context<S>;
export function context(options: Options<SchemaName> = {}): Context<SchemaName> {
    return {schema: options.schema ?? "Graph", document: options.document ?? "<memory>"};
}

// Neither key is re-exported. Callers only get independent copies of graph data.
export const read = Symbol("read");
export const snapshot = Symbol("snapshot");
export const query = Symbol("query");

/** A graph accepted by Rust. Call graph() to get an editable copy. */
export class Checked<S extends SchemaName = SchemaName> {
    readonly #graph: GraphFor<S>;
    readonly #options: Context<S>;

    private constructor(token: typeof read, graph: GraphFor<S>, options: Context<S>) {
        if (token !== read) throw new TypeError("Use Checked.new(graph) or read a document");
        this.#graph = graph;
        this.#options = options;
    }

    static [read]<S extends SchemaName>(graph: GraphFor<S>, options: Context<S>): Checked<S> {
        return new Checked(read, graph, options);
    }

    [snapshot]() {
        return {graph: this.#graph, options: this.#options};
    }

    /** Check reference, schema and policy rules on an edited graph. */
    static new<S extends SchemaName>(graph: NoInfer<GraphFor<S>>, options: Options<S> & {schema: S}): Checked<S>;
    static new(graph: api.Graph, options?: Options): Checked<"Graph" | "Dag">;
    static new(graph: GraphFor<SchemaName>, options: Options<SchemaName> = {}): Checked {
        const scope = context(options);
        return Checked[read](api.check(graph, scope), scope);
    }

    /** Changing this copy cannot invalidate any existing query. */
    graph(): GraphFor<S> { return structuredClone(this.#graph); }

    /** Start a view over every arrow. */
    analysis(): api.Analysis<S> { return new api.Analysis(this); }

    /** Visit node positions in declaration order. */
    nodeIndices() { return this.#graph.nodes.keys(); }

    /** Visit arrow positions in declaration order. */
    edgeIndices() { return this.#graph.edges.keys(); }

    /** Look up the node ID at a declaration position. */
    nodeAt(index: number): string | null {
        if (!isPosition(index))
            throw failure(this.#options.document, "index", "expected a non-negative position that fits the reader");
        return this.#graph.nodes.at(index)?.id ?? null;
    }

    /** Get both target and arrow positions from a node position. */
    linksFrom(source: number) { return api.linksFrom(this.#graph, source, this.#options); }

    /** Pair each target position with the corresponding arrow. */
    outgoing(source: number): [number, EdgeFor<S>][] {
        return this.linksFrom(source).map(({node, edge}) =>
            [node, structuredClone(this.#graph.edges[edge]!) as EdgeFor<S>]);
    }

    /** Count the bytes in the Rust adjacency index. */
    indexBytes() { return api.indexBytes(this.#graph, this.#options); }

    /** List possible outcomes of each arrow. Unknown results are null. */
    outcomes() { return api.outcomes(this.#graph, this.#options); }

    /** Find a certificate that the root reaches every node. */
    reachabilityFrom(root: string) {
        return new Reachability(api.reachabilityFrom(this.#graph, root, this.#options).tree_edges);
    }
}

/** Read a graph with a schema chosen independently of its text. */
export function fromStr<S extends SchemaName = "Graph">(source: string, ...args: ReadArgs<S>): Checked<S> {
    const scope = context<S>(...args);
    return Checked[read](api.parse(source, scope), scope);
}

/** Identify the document in diagnostics without opening a file. */
export function fromStrAt<S extends SchemaName = "Graph">(document: string, source: string, ...args: ReadArgs<S>): Checked<S> {
    return fromStr<S>(source, {...context<S>(...args), document});
}

/** A discovery tree that can be stored and verified against another revision. */
export class Reachability {
    constructor(readonly treeEdges: number[]) {}

    /** Check the tree against a graph and starting ID. */
    verify(checked: Checked, root: string): boolean {
        const {graph, options} = checked[snapshot]();
        return api.verifyReachability(graph, root, {tree_edges: this.treeEdges}, options);
    }
}

/** A directed walk with node IDs and original arrow positions in visit order. */
export class Path {
    constructor(readonly nodes: string[], readonly edges: number[]) {}

    /** Locate each arrow in the original document, in traversal order. */
    edgeSpans(doc: Document): api.Span[] { return doc.edgeSpans(this.edges); }
}

// Paths may occur in a proof's trace, its evidence or an order's cycle.
// The generated call supplies just the locations in its own Rust result type.
function asPath(value: unknown, fields: string[]): unknown {
    if (value === null || typeof value !== "object") return value;
    const [key, ...tail] = fields;
    if (key === undefined) {
        const path = value as api.Path;
        return new Path(path.nodes, path.edges);
    }
    if (key === "*" && Array.isArray(value)) return value.map(item => asPath(item, tail));
    const record = value as Record<string, unknown>;
    if (Object.hasOwn(record, key)) record[key] = asPath(record[key], tail);
    return record;
}

type Project = {
    readonly [read]: true;
    graph: Pick<api.GraphInstance, "edges">;
    options: {schema: null; document: string};
    definition: api.SchemaDefinition;
    source: string;
};
type ViewEdge<S> = S extends SchemaName ? EdgeFor<S> : api.EdgeInstance;

export class View<S extends SchemaName | null> {
    readonly #checked: Checked<NonNullable<S>> | Project;
    readonly #selection: number[] | undefined;

    constructor(checked: Checked<NonNullable<S>> | Project, selection?: number[]) {
        if (!(checked instanceof Checked) && !checked[read]) throw new TypeError("Use a checked graph");
        this.#checked = checked;
        this.#selection = selection;
    }

    /** Narrow this view by predicate or original edge positions. An empty list keeps none. */
    select(keep: readonly number[] | ((edge: ViewEdge<S>) => boolean)): api.Analysis<S> {
        const {graph, options} = this.#checked instanceof Checked ? this.#checked[snapshot]() : this.#checked;
        const previous = this.#selection;
        let selected: number[];
        if (typeof keep === "function") {
            selected = [];
            for (const i of previous ?? graph.edges.keys()) {
                if (keep(structuredClone(graph.edges[i]!) as ViewEdge<S>)) selected.push(i);
            }
        } else {
            for (const [offset, index] of keep.entries()) {
                if (!Number.isInteger(index) || index < 0 || index >= graph.edges.length)
                    throw failure(options.document, `selection[${offset}]`, "unknown edge position");
            }
            const wanted = new Set(keep);
            selected = previous ? previous.filter(i => wanted.has(i)) : [...wanted].sort((a, b) => a - b);
        }
        return new api.Analysis<S>(this.#checked, selected);
    }

    protected [query]<T>(op: string, args: Record<string, unknown> = {}, paths: string[][] = []): T {
        const input = this.#checked instanceof Checked ? this.#checked[snapshot]() : this.#checked;
        const params = {...args, selection: this.#selection};
        let value = "definition" in input
            ? call("schema_analysis", input.options, {source: input.source, args: {...params, query: op, definition: input.definition}})
            : call(op, input.options, {graph: input.graph, args: params});
        for (const fields of paths) value = asPath(value, fields);
        return value as T;
    }
}

/** A checked producer and outcome. The JSON representation is a node.outcome string. */
export class Requirement extends String {
    private constructor(reference: api.Requirement) { super(reference); }

    /** Check both identifiers before joining them. */
    static new(node: string, outcome: string) { return new Requirement(api.requirement(node, outcome)); }
    /** Check the spelling of a node.outcome string. */
    static fromStr(reference: string) {
        api.requirementParts(reference);
        return new Requirement(reference);
    }
    node() { return this.split(".")[0]!; }
    port() { return this.split(".")[1]!; }
}

/** Encode literal keys and indices as a source map path. */
export class Segment {
    readonly #value: api.Segment;
    constructor(value: api.Segment) { this.#value = value; }

    /** Encode an array of literal keys and indices. */
    static path(parts: Segments) { return api.fieldPath(segments(parts)); }
    valueOf() { return this.#value; }
    push(path: string) { return api.push(this.#value, path); }
    ends(path: string) { return api.ends(this.#value, path); }
}

export type Segments = readonly (Segment | api.Segment)[];
export function segments(parts: Segments) {
    return parts.map(part => part instanceof Segment ? part.valueOf() : part);
}
