import type { Graph, GraphFor, Options, ReadArgs, SchemaName } from "./codegen/api.js";
import { format } from "./codegen/api.js";
import { type Checked, context, fromStrAt } from "./graph.js";
import { GraafError, failure } from "./runtime.js";

/** A File in the browser or Node. Only its name and bytes are needed. */
export interface SourceFile {
    readonly name: string;
    arrayBuffer(): Promise<ArrayBuffer>;
}

/** Read a UTF-8 file without replacing invalid bytes or dropping its byte order mark. */
export async function fromFile<S extends SchemaName = "Graph">(file: SourceFile, ...args: ReadArgs<S>): Promise<Checked<S>> {
    return fromStrAt<S>(file.name, await readText(file), ...args);
}

export async function readText(file: SourceFile): Promise<string> {
    try {
        const bytes = await file.arrayBuffer();
        return new TextDecoder("utf-8", {fatal: true, ignoreBOM: true}).decode(bytes);
    } catch (error) {
        throw failure(file.name, "$", String(error));
    }
}

/** A text sink. Its write method may return a promise. */
export interface Writer {
    write(text: string): unknown;
}

/** Check and format the entire graph before sending any text to the writer. */
export function toWriter<S extends SchemaName>(writer: Writer, graph: NoInfer<GraphFor<S>>, options: Options<S> & {schema: S}): Promise<void>;
export function toWriter(writer: Writer, graph: Graph, options?: Options): Promise<void>;
export async function toWriter(writer: Writer, graph: GraphFor<SchemaName>, options: Options<SchemaName> = {}): Promise<void> {
    const scope = context(options);
    const text = format(graph, scope);
    try {
        await writer.write(text);
    } catch (error) {
        if (error instanceof GraafError) throw error;
        throw failure(scope.document, "$", String(error));
    }
}
