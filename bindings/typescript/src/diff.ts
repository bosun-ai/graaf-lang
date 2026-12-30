import * as api from "./codegen/api.js";
import { type Checked, snapshot } from "./graph.js";
import type { Schema } from "./project.js";
import { failure } from "./runtime.js";

export type {
    Change, DocumentCheck, DocumentSource, Rename, SchemaChange, SchemaComparison, SchemaValue, Status
} from "./codegen/api.js";

/** Compare declarations and check the supplied documents under both schemas. */
export function compareSchemas(before: Schema, after: Schema, documents: api.DocumentSource[]): api.SchemaComparison {
    return api.schemaCompare(before.definition, after.definition, documents);
}

/** The same claim evaluated on both checked revisions. */
export class Policy {
    readonly claim: api.Claim;
    readonly before: api.Status;
    readonly after: api.Status;

    constructor(value: api.Policy) {
        this.claim = value.claim;
        this.before = value.before;
        this.after = value.after;
    }

    /** A different trace alone does not change the decision. */
    changed() { return this.before.status !== this.after.status; }
}

/** Structural changes and policy decisions from one comparison. */
export class Comparison {
    readonly #data: api.Comparison;
    constructor(result: api.Comparison) { this.#data = result; }
    changes() { return this.#data.changes; }
    policies() { return this.#data.policies.map(value => new Policy(value)); }
    isEmpty() { return this.#data.is_empty; }
    toString() { return this.#data.summary; }
}

function pair(before: Checked, after: Checked) {
    const a = before[snapshot](), b = after[snapshot]();
    if (a.options.schema !== b.options.schema)
        throw failure(b.options.document, "schema", "comparisons require the same schema");
    return {before: a.graph, after: b.graph, options: a.options};
}

/** Compare revisions and check the same policies on both sides. */
export function compare(before: Checked, after: Checked, options: {renames?: api.Rename[]; claims?: api.Claim[]} = {}) {
    const p = pair(before, after);
    return new Comparison(api.compare(p.before, p.after, {...options, ...p.options}));
}

/** Match nodes by a JSON pointer to a unique string, for example /meta/key. */
export function compareBy(before: Checked, after: Checked, identity: string) {
    const p = pair(before, after);
    return new Comparison(api.compareBy(p.before, p.after, identity, p.options));
}
