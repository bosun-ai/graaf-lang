import * as api from "./codegen/api.js";
import type { GraphFor, ReadArgs, SchemaName, Span } from "./codegen/api.js";
import { Checked, context, read, type Context } from "./graph.js";
import { call, failure } from "./runtime.js";

export type SourceMap = Record<string, Span>;
const locate = Symbol("locate");
const identify = Symbol("identify");
export const position = Symbol("position");
export const enqueue = Symbol("enqueue");
const scope = Symbol("scope");

/** An arrow from a particular document revision. Use Document.edge to get one. */
export class Occurrence {
    readonly #revision: object;
    readonly #index: number;
    private constructor(revision: object, index: number) {
        this.#revision = revision;
        this.#index = index;
    }

    static [locate](revision: object, index: number) { return new Occurrence(revision, index); }

    [identify](revision: object, document: string): number {
        if (revision !== this.#revision)
            throw failure(document, `edges[${this.#index}]`, "arrow belongs to another revision");
        return this.#index;
    }
}

/** Source, graph and byte ranges belonging to a single revision. */
export class Document<S extends SchemaName = SchemaName> {
    readonly #source: string;
    readonly #located: api.LocatedGraphFor<S>;
    readonly #checked: Checked<S>;
    readonly #options: Context<S>;

    private constructor(source: string, options: Context<S>) {
        this.#source = source;
        this.#options = options;
        this.#located = api.parseWithSpans(source, options);
        this.#checked = Checked[read](this.#located.graph as GraphFor<S>, options);
    }

    /** Read a document. Keep the path on every error from this revision. */
    static parse<S extends SchemaName = "Graph">(document: string, source: string, ...args: ReadArgs<S>): Document<S> {
        return new Document(source, {...context<S>(...args), document});
    }

    [scope]() { return this.#options; }
    source() { return this.#source; }
    checked() { return this.#checked; }
    locations(): SourceMap { return structuredClone(this.#located.locations); }
    hasComments() { return this.#located.has_comments; }
    intoParts(): [string, Checked<S>, SourceMap] { return [this.source(), this.checked(), this.locations()]; }
    syntax() { return new Syntax(this.#source, this.#options, this.#located); }

    /** Locate a path's arrows in visit order. */
    edgeSpans(edges: number[]) { return api.edgeSpans(this.#source, edges, this.#options); }

    /** Identify one arrow in this revision by its declaration position. */
    edge(index: number) {
        if (!Number.isInteger(index) || index < 0 || index >= this.#located.graph.edges.length)
            throw failure(this.#options.document, `edges[${index}]`, "unknown edge position");
        return Occurrence[locate](this, index);
    }

    /** Start a batch of changes to the original source. */
    edit(): api.Edit<S> { return new api.Edit(this); }

    /** Inspect a replacement graph before saving it. */
    preview(target: GraphFor<S>) {
        return new Preview(api.preview(this.#source, target, this.#options));
    }
}

/** A checked candidate. A rewrite may discard comments. */
export class Preview {
    readonly #value: api.Preview;
    constructor(value: api.Preview) { this.#value = value; }
    source() { return this.#value.source; }
    isRewrite() { return this.#value.is_rewrite; }
}

export class Batch<S extends SchemaName> {
    readonly #doc: Document<S>;
    readonly #changes: unknown[] = [];
    constructor(doc: Document<S>) { this.#doc = doc; }

    protected [position](occurrence: Occurrence) {
        return occurrence[identify](this.#doc, this.#doc[scope]().document);
    }

    protected [enqueue](change: unknown) { this.#changes.push(structuredClone(change)); }

    /** Check all changes together. The original source stays intact on failure. */
    apply(): Document<S> {
        const options = this.#doc[scope]();
        const text = call<string>("edit", options, {source: this.#doc.source(), args: {edits: this.#changes}});
        return Document.parse<S>(options.document, text, options);
    }
}

/** Read the graph and its UTF-8 byte ranges together. */
export function fromStrWithSpans<S extends SchemaName = "Graph">(source: string, ...args: ReadArgs<S>): [Checked<S>, SourceMap] {
    const doc = Document.parse<S>(args[0]?.document ?? "<memory>", source, ...args);
    return [doc.checked(), doc.locations()];
}

/** Token ranges use UTF-8 bytes with an exclusive end. */
export class Syntax {
    readonly arrows: Span[];
    readonly comments: Span[];
    readonly body: Span;

    readonly #source: string;
    readonly #options: Context<SchemaName>;

    constructor(source: string, options: Context<SchemaName>, value: api.LocatedGraphFor<SchemaName>) {
        this.#source = source;
        this.#options = options;
        this.arrows = structuredClone(value.arrows);
        this.comments = structuredClone(value.comments);
        this.body = structuredClone(value.body);
    }
    keyFor(index: number) { return api.syntaxAt(this.#source, index, this.#options).key; }
    groupKey(index: number) { return api.syntaxAt(this.#source, index, this.#options).group_key; }
    declaration(index: number) { return api.syntaxAt(this.#source, index, this.#options).declaration; }
}
