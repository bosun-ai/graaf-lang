import type { ReadArgs, SchemaName } from "./codegen/api.js";
import { Document, type SourceMap, type Syntax } from "./document.js";
import type { Checked } from "./graph.js";

export { dataText, edgeText, nodeText } from "./codegen/api.js";
export { Syntax } from "./document.js";

/** Read syntax tokens, field ranges and the graph together. */
export function withSyntax<S extends SchemaName = "Graph">(source: string, ...args: ReadArgs<S>): [Checked<S>, SourceMap, Syntax] {
    const doc = Document.parse<S>(args[0]?.document ?? "<memory>", source, ...args);
    return [doc.checked(), doc.locations(), doc.syntax()];
}
