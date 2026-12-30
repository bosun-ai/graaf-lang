import * as api from "./codegen/api.js";
import type { GraphFor, ReadArgs, SchemaName, Span } from "./codegen/api.js";
import { Checked, context, read, type Context } from "./graph.js";
import * as project from "./project.js";
import { call, failure, isPosition } from "./runtime.js";

export type SourceMap = Record<string, Span>;
const locate = Symbol("locate");
const identify = Symbol("identify");
export const position = Symbol("position");
export const enqueue = Symbol("enqueue");
const apply = Symbol("apply");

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
    readonly #located: api.RevisionGraphFor<S>["located"];
    readonly #checked: Checked<S>;
    readonly #options: Context<S>;

    private constructor(
        token: typeof read, source: string, options: Context<S>, located: api.RevisionGraphFor<S>["located"],
    ) {
        if (token !== read) throw new TypeError("Use Document.parse(document, source)");
        this.#source = source;
        this.#options = options;
        this.#located = located;
        this.#checked = Checked[read](located.graph as GraphFor<S>, options);
    }

    /** Read a document. Keep the path on every error from this revision. */
    static parse(document: string, source: string, options: {schema: project.Schema}): project.SchemaDocument;
    static parse<S extends SchemaName = "Graph">(document: string, source: string, ...args: ReadArgs<S>): Document<S>;
    static parse(document: string, source: string, options: api.Options<SchemaName> | {schema: project.Schema} = {}): Document | project.SchemaDocument {
        if (options.schema instanceof project.Schema) return new project.SchemaDocument(document, source, options.schema);
        const scope = {...context<SchemaName>(options as api.Options<SchemaName>), document};
        return new Document(read, source, scope, api.parseWithSpans(source, scope));
    }

    [apply](edits: unknown[]): Document<S> {
        const {source, located} = call<api.RevisionGraphFor<S>>("apply", this.#options, {
            source: this.#source, args: {edits},
        });
        return new Document<S>(read, source, this.#options, located);
    }

    [position](occurrence: Occurrence) { return occurrence[identify](this, this.#options.document); }
    source() { return this.#source; }
    checked() { return this.#checked; }
    locations(): SourceMap { return structuredClone(this.#located.locations); }
    hasComments() { return this.#located.has_comments; }
    intoParts(): [string, Checked<S>, SourceMap] { return [this.source(), this.checked(), this.locations()]; }
    syntax() { return new Syntax(this.#source, this.#options, this.#located); }

    /** Locate a path's arrows in visit order. */
    edgeSpans(edges: number[]): Span[] {
        const {document} = this.#options;
        if (!Array.isArray(edges)) throw failure(document, "edges", "expected a list of edge positions");
        return Array.from(edges, (index, pos) => {
            if (!isPosition(index))
                throw failure(document, `edges[${pos}]`, "expected a non-negative position that fits the reader");
            const key = `edges[${index}]`;
            const {locations} = this.#located;
            const span = Object.hasOwn(locations, key) ? locations[key] : undefined;
            if (!span) throw failure(document, key, "missing edge location");
            return [span[0], span[1]] as const;
        });
    }

    /** Identify one arrow in this revision by its declaration position. */
    edge(index: number) {
        if (!isPosition(index) || index >= this.#located.graph.edges.length)
            throw failure(this.#options.document, `edges[${index}]`, "unknown edge position");
        return Occurrence[locate](this, index);
    }

    /** Start a batch of changes to the original source. */
    edit(): api.Edit<S> { return new api.Edit(this); }

    /** Format this revision and return checked text with fresh byte ranges. */
    format(): Document<S> {
        const {source, located} = api.formatDocument(this.#source, this.#options);
        return new Document<S>(read, source, this.#options, located);
    }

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
        return this.#doc[position](occurrence);
    }

    protected [enqueue](change: unknown) { this.#changes.push(structuredClone(change)); }

    /** Check all changes together. The original source stays intact on failure. */
    apply(): Document<S> {
        return this.#doc[apply](this.#changes);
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
    readonly statements: number[];
    readonly strings: Span[];
    readonly comments: Span[];
    readonly body: Span;

    readonly #source: string;
    readonly #options: Context<SchemaName>;

    constructor(source: string, options: Context<SchemaName>, value: api.LocatedGraphFor<SchemaName>) {
        this.#source = source;
        this.#options = options;
        this.arrows = structuredClone(value.arrows);
        this.statements = value.statements.slice();
        this.strings = structuredClone(value.strings);
        this.comments = structuredClone(value.comments);
        this.body = structuredClone(value.body);
    }
    keyFor(index: number) { return api.syntaxAt(this.#source, index, this.#options).key; }
    groupKey(index: number) { return api.syntaxAt(this.#source, index, this.#options).group_key; }
    declaration(index: number) { return api.syntaxAt(this.#source, index, this.#options).declaration; }
}
