import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import type { ReadArgs, SchemaName } from "./codegen/api.js";
import { fromFile as readSource, type SourceFile } from "./io.js";
import { initSync } from "./codegen/native.js";

initSync({module: readFileSync(new URL("./codegen/native_bg.wasm", import.meta.url))});
export * from "./index.js";

/** Read either a local path, a file URL or a File in Node. */
export function fromFile<S extends SchemaName = "Graph">(file: string | URL | SourceFile, ...args: ReadArgs<S>) {
    if (typeof file !== "string" && !(file instanceof URL)) return readSource<S>(file, ...args);
    const name = typeof file === "string" ? file : fileURLToPath(file);
    return readSource<S>({name, async arrayBuffer() {
        const bytes = await readFile(name);
        return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
    }}, ...args);
}
