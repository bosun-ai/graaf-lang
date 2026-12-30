import {createHighlighterCore, hastToHtml} from "@shikijs/core";
import {createJavaScriptRegexEngine} from "@shikijs/engine-javascript";
import dark from "@shikijs/themes/github-dark";
import light from "@shikijs/themes/github-light";
import grammar from "@bosun-ai/graaf-lang/textmate" with {type: "json"};

const options = {lang: "graaf", theme: "github-dark", structure: "inline"};

// A partial last line can still change its meaning. Only cache complete lines.
function stream(highlighter) {
    let offset = 0, html = "", grammarState;
    return text => {
        const end = text.lastIndexOf("\n");
        if (end >= offset) {
            const lines = highlighter.codeToHast(text.slice(offset, end), {...options, grammarState});
            html += hastToHtml(lines) + "<br>";
            grammarState = highlighter.getLastGrammarState(lines);
            offset = end + 1;
        }
        return html + highlighter.codeToHtml(text.slice(offset), {...options, grammarState});
    };
}

export async function run(start, example, updates, round) {
    const highlighter = await createHighlighterCore({
        langs: [grammar], themes: [dark, light], engine: createJavaScriptRegexEngine(),
    });
    const first = highlighter.codeToHtml(example, {lang: "graaf", theme: dark.name});
    const startupMs = performance.now() - start;
    const second = highlighter.codeToHtml(example, {lang: "graaf", theme: light.name});
    const render = text => highlighter.codeToHtml(text, options);
    const append = stream(highlighter);
    let expected = 0;
    for (const text of updates) {
        const html = render(text);
        if (append(text) !== html) throw Error("Different HTML at character " + text.length);
        expected += html.length;
    }

    const sample = {startupMs};
    const methods = [["fullMs", render], ["streamMs", stream(highlighter)]];
    if (round % 2) methods.reverse();
    for (const [name, highlight] of methods) {
        let total = 0;
        const before = performance.now();
        for (const text of updates) total += highlight(text).length;
        sample[name] = performance.now() - before;
        if (total !== expected) throw Error("Incomplete output for " + name);
    }
    highlighter.dispose();
    return {html: first + second, sample};
}
