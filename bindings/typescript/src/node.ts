import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import type { ReadArgs, SchemaName } from "./codegen/api.js";
import { fromFile as readSource, type SourceFile } from "./io.js";
import * as project from "./project.js";
import { initSync } from "./codegen/native.js";

initSync({module: readFileSync(new URL("./codegen/native_bg.wasm", import.meta.url))});
export * from "./index.js";

/** Read either a local path, a file URL or a File in Node. */
export function fromFile<S extends SchemaName = "Graph">(file: string | URL | SourceFile, ...args: ReadArgs<S>) {
    return readSource<S>(localFile(file), ...args);
}

function localFile(file: string | URL | SourceFile): SourceFile {
    if (typeof file !== "string" && !(file instanceof URL)) return file;
    const name = typeof file === "string" ? file : fileURLToPath(file);
    return {name, async arrayBuffer() {
        const bytes = await readFile(name);
        return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
    }};
}

export namespace runtime {
    export import Document = project.Document;
    export type Graph = project.Graph;
    export type Node = project.Node;
    export type Edge = project.Edge;

    /** Read a checked project schema from a Node path, file URL or File. */
    export class Schema extends project.Schema {
        static override async load(file: string | URL | SourceFile) {
            return super.load(localFile(file));
        }
    }
}
