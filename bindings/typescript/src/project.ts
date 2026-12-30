import * as api from "./codegen/api.js";
import { read } from "./graph.js";
import { readText, type SourceFile } from "./io.js";
import { failure } from "./runtime.js";

/** A checked project schema, independent of the built-in catalog. */
export class Schema {
    readonly #definition: api.SchemaDefinition;

    protected constructor(definition: api.SchemaDefinition) {
        this.#definition = definition;
    }

    /** Read a UTF-8 schema file. In Node a local path or file URL also works. */
    static async load(file: SourceFile): Promise<Schema> {
        return this.fromStrAt(file.name, await readText(file));
    }

    /** Check a Schema document held in memory. */
    static fromStrAt(document: string, source: string): Schema {
        return new this(api.schemaFromStrAt(source, document));
    }

    /** Check a JSON string or the typed data returned by definition. */
    static fromJsonAt(document: string, source: string | api.SchemaDefinition): Schema {
        let text: string;
        try {
            text = typeof source === "string" ? source : JSON.stringify(source);
        } catch (error) {
            throw failure(document, "$", String(error));
        }
        return new this(api.schemaFromJsonAt(text, document));
    }

    /** The name expected before the opening brace. */
    get name(): string { return this.#definition.name; }

    /** Return a copy suitable for editing or exchanging as JSON. */
    get definition(): api.SchemaDefinition { return structuredClone(this.#definition); }

    /** Return checked data, including outgoing links for each node position. */
    parse(document: string, source: string): api.GraphInstance {
        return api.schemaParse(this.#definition, source, document);
    }

    /** Check a project file and query its connections by their original positions. */
    analysis(document: string, source: string): api.Analysis<null> {
        return new api.Analysis<null>({
            [read]: true, graph: {edges: this.parse(document, source).edges}, options: {schema: null, document},
            definition: this.#definition, source,
        });
    }

    /** Return the graph and byte ranges of its fields in this source. */
    parseWithSpans(document: string, source: string): api.GraphRead {
        return api.schemaParseWithSpans(this.#definition, source, document);
    }

    /** Ask the Rust reader what can follow this incomplete document. */
    expected(prefix: string): api.Expected | null {
        return api.schemaExpected(this.#definition, prefix);
    }

    /** List compatible arrow names once, in declaration order. */
    suggestEdges(options: {sourceKind?: string; targetKind?: string} = {}): string[] {
        return api.schemaSuggestEdges(this.#definition, options);
    }

    /** Check the graph and format it as Graaf text. */
    format(document: string, source: string): string {
        return api.schemaFormat(this.#definition, source, document);
    }

    /** Write the schema itself as a Graaf document. */
    toString(): string { return api.schemaToString(this.#definition); }
}

/** A read-only source revision checked against a project schema. */
export class SchemaDocument {
    readonly #source: string;
    readonly #read: api.GraphRead;

    constructor(document: string, source: string, schema: Schema) {
        this.#source = source;
        this.#read = schema.parseWithSpans(document, source);
    }

    /** Return the original text. */
    source(): string { return this.#source; }

    /** Return a copy of the checked graph. */
    checked(): api.GraphInstance { return structuredClone(this.#read.graph); }

    /** Return half-open UTF-8 byte ranges by field path. */
    locations(): Record<string, api.Span> { return structuredClone(this.#read.locations); }
}
