import { execFileSync } from "node:child_process";
import { cpSync, rmSync } from "node:fs";
import { join } from "node:path";

function cargo(...args) {
    return execFileSync("cargo", [...args, "--locked"], {encoding:"utf8"});
}

const {target_directory} = JSON.parse(cargo("metadata", "--no-deps", "--format-version=1"));
const target = "wasm32-unknown-unknown";
cargo("build", "--release", "--lib", "-p", "graaf-packages", "--target", target, "--features", "typescript");
// Do not pack stale modules from an earlier build.
rmSync(new URL("./dist/", import.meta.url), {recursive: true, force: true});
execFileSync("wasm-bindgen", [
    join(target_directory, target, "release", "graaf_packages.wasm"),
    "--target", "web", "--out-name", "native", "--out-dir", "dist/codegen",
], {stdio:"inherit"});
cpSync("../../docs", "dist/guides", {recursive: true});
cpSync("../../grammars/graaf.tmLanguage.json", "dist/graaf.tmLanguage.json");
