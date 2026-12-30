// Read the Rust record schemas on stdin. The package supplies the runtime
// classes for checked requirements and paths with source locations.
import { readFileSync } from "node:fs";
import { compile } from "json-schema-to-typescript";

const schema = JSON.parse(readFileSync(0, "utf8"));
const types = schema.$defs;
types.Json.tsType = "null | boolean | number | string | Json[] | { [key: string]: Json }";
types.Span.tsType = "readonly [number, number]";
types.Requirement.tsType = "string | Fact";
types.Path.tsType = 'import("../graph.js").Path';

process.stdout.write(await compile(schema, "SchemaInfo", {
    additionalProperties: false,
    unreachableDefinitions: true,
    bannerComment: "",
    style: {tabWidth: 4, printWidth: 110},
}));
