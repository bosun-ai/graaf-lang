import init from "./codegen/native.js";

await init({module_or_path: new URL("./codegen/native_bg.wasm", import.meta.url)});
export * from "./index.js";
