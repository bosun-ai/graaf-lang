import { request } from "./codegen/native.js";
import type { Conflict, Diagnostic, GraphFor, Options, SchemaName, Span } from "./codegen/api.js";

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

export function call<T>(op: string, options: Options<SchemaName> | {schema: null; document: string}, data: {source?: string; graph?: GraphFor<SchemaName>; args?: Record<string, unknown>} = {}): T {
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

/** Local positions must fit the same usize as the wasm32 reader. */
export function isPosition(index: number) {
    return Number.isInteger(index) && index >= 0 && index <= 0xffff_ffff;
}

export function failure(document: string, path: string, message: string) {
    return new GraafError({document: document || "<memory>", path, message, span: null, route: []});
}
