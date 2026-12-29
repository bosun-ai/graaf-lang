import type { Options, SchemaName } from "./codegen/api.js";
import { Document, type SourceMap, type Syntax } from "./document.js";
import type { Checked } from "./graph.js";

export { dataText, edgeText, nodeText } from "./codegen/api.js";
export { Syntax } from "./document.js";

/** Read syntax tokens, field ranges and the graph together. */
export function withSyntax<S extends SchemaName = "Graph">(source: string, options: Options<S> = {}): [Checked<S>, SourceMap, Syntax] {
    const doc = Document.parse(options.document ?? "<memory>", source, options);
    return [doc.checked(), doc.locations(), doc.syntax()];
}
