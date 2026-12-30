import { request } from "./codegen/native.js";
import type { Conflict, Diagnostic, GraphFor, GraphRead, Options, SchemaName, Span } from "./codegen/api.js";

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

function unsafeInteger(value: number): boolean {
    return Number.isInteger(value) && !Number.isSafeInteger(value);
}

function exactNumber(_key: string, value: unknown): unknown {
    if (typeof value === "number" && (!Number.isFinite(value) || unsafeInteger(value))) {
        throw new RangeError("expected a finite number in the safe integer range");
    }
    return value;
}

// Only consult Rust's field ranges after a conversion fails. A successful
// parse needs neither a source map nor another trip through WebAssembly.
function unsafeLocation(source: string, reply: string) {
    const {ok}: {ok?: GraphRead} = JSON.parse(reply);
    if (!ok) return;
    const bytes = new TextEncoder().encode(source);
    const decoder = new TextDecoder();
    let first: {path: string; span: Span} | undefined;
    for (const [path, span] of Object.entries(ok.locations)) {
        const [start, end] = span;
        if (first && start >= first.span[0]) continue;
        const value = Number(decoder.decode(bytes.subarray(start, end)));
        if (unsafeInteger(value)) first = {path, span};
    }
    return first;
}

export function call<T>(op: string, options: Options<SchemaName> | {schema: null; document: string}, data: {source?: string; graph?: GraphFor<SchemaName>; args?: Record<string, unknown>} = {}): T {
    const {schema = "Graph", document = "<memory>"} = options;
    let reply: {ok: T} | {error: Diagnostic};
    let raw: string | undefined;
    try {
        const input = JSON.stringify({op, schema, document, ...data}, exactNumber);
        raw = request(input);
        reply = JSON.parse(raw, exactNumber);
    } catch (error) {
        let location;
        if (error instanceof RangeError && raw && data.source &&
            (op === "schema_parse" || op === "schema_parse_with_spans")) {
            const read = op === "schema_parse_with_spans" ? raw :
                request(JSON.stringify({op: "schema_parse_with_spans", schema, document, ...data}));
            location = unsafeLocation(data.source, read);
        }
        throw new GraafError({document, path: "$", message: String(error), span: null, route: [], ...location});
    }
    if ("error" in reply) throw new GraafError(reply.error);
    return reply.ok;
}

/** Local positions must fit the same usize as the wasm32 reader. */
export function isPosition(index: number) {
    return Number.isInteger(index) && index >= 0 && index <= 0xffff_ffff;
}

export function failure(document: string, path: string, message: string) {
    return new GraafError({document: document || "<memory>", path, message, span: null, route: []});
}
