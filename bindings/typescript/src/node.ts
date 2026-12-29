import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import type { Options, SchemaName } from "./codegen/api.js";
import { fromFile as readSource, type SourceFile } from "./io.js";
import { initSync } from "./codegen/native.js";

initSync({module: readFileSync(new URL("./codegen/native_bg.wasm", import.meta.url))});
export * from "./index.js";

/** Read either a local path, a file URL or a File in Node. */
export function fromFile<S extends SchemaName = "Graph">(file: string | URL | SourceFile, options: Options<S> = {}) {
    if (typeof file !== "string" && !(file instanceof URL)) return readSource(file, options);
    const name = typeof file === "string" ? file : fileURLToPath(file);
    return readSource({name, async arrayBuffer() {
        const bytes = await readFile(name);
        return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
    }}, options);
}
