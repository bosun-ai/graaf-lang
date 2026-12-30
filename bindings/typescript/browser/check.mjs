import assert from "node:assert/strict";
import {appendFileSync, mkdirSync, readFileSync, writeFileSync} from "node:fs";
import {gzipSync} from "node:zlib";
import {build} from "esbuild";
import {chromium} from "playwright-core";
import {fromStr, toString} from "@bosun-ai/graaf-lang";

const out = process.argv[2] ?? "dist/highlighting";
mkdirSync(out, {recursive: true});
const example = readFileSync("../../examples/codebase/codebase.graaf", "utf8");
const nodes = Array.from({length: 96}, (_, i) => ({
    id: "step" + i, kind: {Data: `Process ${i}\n{{ result }} -> "ok" // output`},
}));
const edges = nodes.slice(1).map(({id}, i) => ({from: nodes[i].id, to: id, on: "pass"}));
const dag = {entry: nodes[0].id, nodes, edges};
const source = toString(dag, {schema: "Dag"});
assert.deepEqual(fromStr(source, {schema: "Dag"}).graph(), dag);
assert.ok(source.includes('"""'), "The stream must cross multiline strings");
const chunk = 128;
const updates = Array.from({length: Math.ceil(source.length / chunk)}, (_, i) => source.slice(0, (i + 1) * chunk));
writeFileSync(out + "/stream.graaf", source);

const bundle = await build({
    entryPoints: ["browser/highlight.mjs"], bundle: true, minify: true,
    platform: "browser", format: "esm", write: false,
});
const code = bundle.outputFiles[0].text;
const browser = await chromium.launch({executablePath: process.env.CHROME_PATH ?? "/usr/bin/google-chrome"});
const samples = [];
// Start the timer in each fresh page after the browser has received the bundle.
try {
    for (let round = 0; round < 7; round++) {
        const page = await browser.newPage({offline: true, viewport: {width: 772, height: 480}});
        const {html, sample} = await page.evaluate(async ({code, example, updates, round}) => {
            const url = URL.createObjectURL(new Blob([code], {type: "text/javascript"}));
            const start = performance.now();
            const {run} = await import(url);
            return run(start, example, updates, round);
        }, {code, example, updates, round});
        samples.push(sample);
        if (round === 0) {
            const preview = `<!doctype html><meta charset="utf-8"><title>Graaf in Shiki</title>
<style>body{margin:0}pre{margin:0;padding:24px 32px;font:16px/1.5 monospace}</style>${html}`;
            await page.setContent(preview);
            const blocks = await page.locator("pre").evaluateAll(items => items.map(pre => ({
                text: pre.textContent, background: getComputedStyle(pre).backgroundColor,
                colors: new Set([...pre.querySelectorAll("span")].map(s => getComputedStyle(s).color)).size,
                fits: pre.scrollWidth === pre.clientWidth,
            })));
            assert.equal(blocks.length, 2);
            assert.notEqual(blocks[0].background, blocks[1].background);
            for (const block of blocks) {
                assert.equal(block.text, example);
                assert.ok(block.colors >= 4 && block.fits, JSON.stringify(block));
            }
            writeFileSync(out + "/preview.html", preview);
            await page.screenshot({path: out + "/preview.png", fullPage: true});
        }
        await page.close();
    }
} finally {
    await browser.close();
}

const medians = Object.fromEntries(Object.keys(samples[0]).map(key => [
    key, samples.map(row => row[key]).sort((a, b) => a - b)[Math.floor(samples.length / 2)],
]));
const report = {
    chromium: browser.version(), bundleBytes: Buffer.byteLength(code), gzipBytes: gzipSync(code).length,
    inputBytes: Buffer.byteLength(source), chunk, updates: updates.length, medians, samples,
};
writeFileSync(out + "/samples.json", JSON.stringify(report, null, 2) + "\n");
const summary = `### Shiki in Chromium ${report.chromium}

Both methods produced the same HTML at all ${updates.length} updates of a ${report.inputBytes}-byte graph.
Medians over ${samples.length} fresh pages, excluding network, layout and paint.

| Bundle (gzip) | Import through first highlight | All updates in full | All updates reusing finished lines |
| ---: | ---: | ---: | ---: |
| ${report.gzipBytes} B | ${medians.startupMs.toFixed(1)} ms | ${medians.fullMs.toFixed(1)} ms | ${medians.streamMs.toFixed(1)} ms |
`;
console.log(summary);
if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary);
