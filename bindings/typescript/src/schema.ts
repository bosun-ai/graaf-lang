import * as api from "./codegen/api.js";
import type { SchemaName } from "./codegen/api.js";

export { isIdentifier } from "./codegen/api.js";

/** A declaration knows which field names it reserves. */
export interface Declaration extends api.Declaration {
    isReserved(key: string): boolean;
}

export interface DeclaredMap extends Omit<api.DeclaredMap, "declaration"> {
    declaration: Declaration;
}

export class FieldSet extends Map<string, Declaration> {
    readonly #schema: SchemaName;
    constructor(schema: SchemaName, fields: api.SchemaInfo["fields"]) {
        super();
        this.#schema = schema;
        for (const [field, record] of Object.entries(fields)) this.set(field, this.#declaration(field, record));
    }

    #declaration(field: string, value: api.Declaration): Declaration {
        return {...value, isReserved: key => api.isReserved(field, key, {schema: this.#schema})};
    }

    /** Resolve a field name or alias to its declared names. */
    resolve(field: string): DeclaredMap | null {
        const value = api.resolveField(field, {schema: this.#schema});
        return value && {...value, declaration: this.#declaration(field, value.declaration)};
    }
}

/** Allowed spelling, payload and endpoint kinds of one arrow. */
export interface EdgeVariant extends api.EdgeVariant {}
export class EdgeVariant {
    readonly #schema: SchemaName;
    constructor(schema: SchemaName, value: api.EdgeVariant) {
        this.#schema = schema;
        Object.assign(this, value);
    }

    /** Can this arrow leave a node of this kind? */
    acceptsSource(kind: string) { return api.acceptsSource(this.name, kind, {schema: this.#schema}); }

    /** Can this arrow enter a node of this kind? */
    acceptsTarget(kind: string) { return api.acceptsTarget(this.name, kind, {schema: this.#schema}); }

    /** Can this arrow use the source.kind spelling? */
    supportsDot() { return api.supportsDot(this.name, {schema: this.#schema}); }

    /** Throw a diagnostic if the arrow cannot connect these endpoint kinds. */
    check(sourceKind: string, targetKind: string) {
        api.checkEndpoints(this.name, sourceKind, targetKind, {schema: this.#schema});
    }
}

export interface SchemaInfo extends Omit<api.SchemaInfo, "fields" | "ports"> {
    fields: FieldSet;
    ports: EdgeVariant[];
    suggestEdges(options?: {sourceKind?: string; targetKind?: string}): EdgeVariant[];
}

/** Inspect the selected vocabulary. Use schemars.schemaFor for JSON Schema. */
export function schemaFor(schema: SchemaName = "Graph"): SchemaInfo {
    const value = api.schema(schema);
    const ports = value.ports.map(port => new EdgeVariant(schema, port));
    return {
        ...value, ports, fields: new FieldSet(schema, value.fields),
        suggestEdges(options = {}) {
            return api.suggestEdges({...options, schema}).map(port => new EdgeVariant(schema, port));
        },
    };
}
