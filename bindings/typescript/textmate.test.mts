import assert from "node:assert/strict";
import {globSync, readFileSync} from "node:fs";
import test from "node:test";
import {createShikiPrimitiveAsync, type Grammar} from "@shikijs/primitive";
import {createJavaScriptRegexEngine} from "@shikijs/engine-javascript";
import {createOnigurumaEngine} from "@shikijs/engine-oniguruma";
import grammar from "@bosun-ai/graaf-lang/textmate" with {type: "json"};

const files = globSync(["../../examples/**/*.graaf", "../fixtures/*.graaf"]);

// Feed the grammar one line at a time, just as an editor or streamed fence does.
function scopes(language: Grammar, text: string) {
    const seen = new Map();
    let state = null;
    for (const line of text.split("\n")) {
        const {tokens, ruleStack, stoppedEarly} = language.tokenizeLine(line, state);
        assert.ok(!stoppedEarly, line);
        for (const {startIndex, endIndex, scopes} of tokens) {
            seen.set(line.slice(startIndex, endIndex), scopes.at(-1));
        }
        state = ruleStack;
    }
    return seen;
}

for (const [name, engine] of [
    ["JavaScript", createJavaScriptRegexEngine()],
    ["Oniguruma", createOnigurumaEngine(import("@shikijs/engine-oniguruma/wasm-inlined"))],
] as const) {
    test(name + " highlights Graaf examples and partial lines", async t => {
        const shiki = await createShikiPrimitiveAsync({engine, langs: [grammar], themes: []});
        t.after(() => shiki.dispose());
        const lang = shiki.getLanguage("graaf");
        assert.equal(grammar.scopeName, "source.graaf");
        assert.ok(files.length > 0);
        for (const file of files) {
            const tokens = scopes(lang, readFileSync(file, "utf8") + "\nAfterDocument");
            assert.equal(tokens.get("AfterDocument"), "entity.name.type.graaf", file);
            if (file.endsWith("codebase.graaf")) {
                for (const kind of ["declares", "references", "contains", "uses"]) {
                    assert.equal(tokens.get(kind), "entity.name.function.graaf", kind);
                }
                assert.equal(tokens.get("line"), "variable.other.property.graaf");
            }
        }

        const fields = scopes(lang, 'node entry: Task { node: 1 requires: false with: null entry: true }');
        for (const key of ["node", "entry", "requires", "with"]) {
            assert.equal(fields.get(key), "variable.other.property.graaf", key);
        }
        const tokens = scopes(lang, "a-b -calls-via(23)-> c requires d.pass // end");
        assert.equal(tokens.get("a-b"), "variable.other.graaf");
        assert.equal(tokens.get("calls-via"), "entity.name.function.graaf");
        assert.equal(tokens.get("23"), "constant.numeric.graaf");
        assert.equal(tokens.get("->"), "keyword.operator.graaf");
        assert.equal(scopes(lang, "a.pass -> b").get("pass"), "entity.name.function.graaf");
        assert.equal(tokens.get("pass"), "constant.other.graaf");
        assert.equal(tokens.get("// end"), "comment.line.double-slash.graaf");

        const body = '{{ x }} -> """ // text';
        for (const quotes of [4, 5, 7, 12]) {
            const fence = '"'.repeat(quotes);
            const stream = scopes(lang, 'a: """"""\r\nb: >' + fence + '\r\n' + body + '\n' + fence + '\nc: Node');
            assert.equal(stream.get(body), "string.quoted.triple.graaf");
            assert.equal(stream.get("Node"), "entity.name.type.graaf");
        }
    });
}
