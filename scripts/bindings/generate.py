"""Regenerate the four Graaf packages from the Rust registry, or check for drift."""

import argparse
from pathlib import Path
import sys

import golang
import python_api
import ruby
import typescript
from contract import Contract
from reference import tables

ROOT = Path(__file__).resolve().parents[2]
PACKAGES = ROOT / "bindings"
INTRO = (ROOT / "src/intro.md").read_text().strip()


def with_intro(path):
    title, rest = path.read_text().split("\n", 1)
    marker = "<!-- End of the introduction from src/intro.md -->"
    _, body = rest.split(marker)
    return f"{title}\n\n{INTRO}\n\n{marker}{body}"


def readme(api, language):
    path = PACKAGES / language / "README.md"
    marker = "<!-- Generated from the Rust registry by scripts/bindings/generate.py -->"
    manual, _ = with_intro(path).split(marker)
    yield manual.rstrip()
    yield "\n" + marker
    yield "By [Timon Vonk](https://github.com/timonv) and [Bosun.ai](https://github.com/bosun-ai).\n"
    filename, syntax = {
        "go": ("example/main.go", "go"),
        "python": ("examples/checkpoint.py", "python"),
        "ruby": ("example.rb", "ruby"),
        "typescript": ("example.mts", "ts"),
    }[language]
    example = (path.parent / filename).read_text().rstrip().expandtabs(4)
    yield "## Find a route around review\n"
    yield "The example checks the review rule twice, before and after removing the shortcut.\n"
    yield f"```{syntax}\n{example}\n```\n"
    yield "The example prints `start -> ship`. After the edit removes that shortcut,"
    yield "the same claim returns `proven`. The original document still has all three arrows."
    yield "Compare the [Rust example](https://github.com/bosun-ai/graaf-lang/blob/main/bindings/src/catalog/checkpoint.rs).\n"
    guide = (ROOT / "docs/schema-files.md").read_text()
    program = guide.split(f"```{syntax}\n", 1)[1].split("\n```", 1)[0]
    yield "## Define your own graph\n"
    yield "A [Graaf schema](https://github.com/bosun-ai/graaf-lang/blob/main/docs/schema-files.md) is a graph too."
    yield "Save [codebase.schema.graaf](https://github.com/bosun-ai/graaf-lang/blob/main/examples/schema/codebase.schema.graaf)"
    yield "and [example.graaf](https://github.com/bosun-ai/graaf-lang/blob/main/examples/schema/example.graaf) together."
    yield "This program checks the file and prints `declares`. Change `42` to `-1` to see a type error.\n"
    yield f"```{syntax}\n{program}\n```\n"
    yield "A loaded schema returns a snapshot with nodes, edges and outgoing links."
    if language != "go":
        yield "A `SchemaDocument` is read-only. Its checked value is the same kind of snapshot."
    yield "For analysis, edits and comparisons, use a built-in or registered graph type.\n"
    if language == "typescript":
        yield "If an integer exceeds JavaScript’s safe range, `parse` and `parseWithSpans` report its field and byte range."
        yield "Use `format` to keep the value as text.\n"
    yield "To [compare two project schemas](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md#compare-project-schemas),"
    yield "supply the same example files to both. The report locates changed declarations and any rejected values.\n"
    yield "## API reference\n"
    yield "For built-in graphs choose `Graph` (the default), `Dag` or `Multigraph` when you read or check data."
    yield "A document for a registered graph keeps its schema and path. Its checked graph creates an analysis view."
    yield "Editing gives you a new revision. Ask that revision for fresh arrow handles.\n"
    yield {
        "python": "Use `import graaf_lang as graaf`. Pass `schema=` and `document=` when reading a buffer.",
        "ruby": "Use `require \"graaf\"`. Pass `schema:` and `document:` when reading a buffer.",
        "typescript": (
            "Use `import * as graaf from \"@bosun-ai/graaf-lang\"`. Set `schema` and `document` in `options`. "
            "For `suggestEdges`, use `sourceKind` and `targetKind`. For `compare`, use `renames` and `claims`."
        ),
        "go": (
            "Use `graaf.New(ctx)` once, then defer `engine.Close(ctx)`. Set `Schema` and `Document` "
            "in `graaf.Options`. Calls that enter Rust return an error as their last result."
        ),
    }[language]
    yield {
        "python": "Use `checked = doc.checked()`, `view = checked.analysis()` and `edit = doc.edit()`.",
        "ruby": "Use `checked = doc.checked`, `view = checked.analysis` and `edit = doc.edit`.",
        "typescript": "Use `const checked = doc.checked()`, `const view = checked.analysis()` and `const edit = doc.edit()`.",
        "go": "Use `checked := doc.Checked()`, `view := checked.Analysis()` and `edit := doc.Edit()`.",
    }[language] + "\n"
    yield "In the tables, `schema` is the loaded `Schema` from the example."
    yield "`info` is the `SchemaInfo` for a registered graph type.\n"
    yield "Queries take node IDs. Node and edge positions start at zero and follow declaration order."
    yield "A selection narrows the current view. An empty list keeps no arrows."
    yield "Positions in paths still refer to the original graph."
    yield from tables(api, language)
    yield "\n[Writing Graaf](https://github.com/bosun-ai/graaf-lang/blob/main/docs/format.md) · " \
          "[Package guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md) · " \
          "[MIT license](https://github.com/bosun-ai/graaf-lang/blob/main/LICENSE)"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if any generated file is stale")
    args = parser.parse_args()
    api = Contract()
    readme_path = ROOT / "README.md"
    files = {
        readme_path: [with_intro(readme_path)],
        PACKAGES / "python/graaf_lang/codegen/models.py": python_api.models(api),
        PACKAGES / "python/graaf_lang/codegen/api.py": python_api.generate(api),
        PACKAGES / "typescript/src/codegen/api.ts": typescript.generate(api),
        PACKAGES / "typescript/src/codegen/index.ts": typescript.exports(api),
        PACKAGES / "go/codegen/_api.go": golang.generate(api),
        PACKAGES / "ruby/lib/graaf/codegen/api.rb": ruby.generate(api),
        PACKAGES / "ruby/sig/codegen/api.rbs": ruby.signatures(api),
    }
    for language in ("python", "typescript", "go", "ruby"):
        files[PACKAGES / language / "README.md"] = readme(api, language)
    stale = []
    for dest, lines in files.items():
        content = "\n".join(lines).rstrip() + "\n"
        if dest.exists() and dest.read_text() == content:
            continue
        if args.check:
            stale.append(str(dest.relative_to(ROOT)))
        else:
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(content)
    if stale:
        sys.exit("Run python3 scripts/bindings/generate.py to update " + ", ".join(stale))
    print(f"{len(api.operations)} operations, {len(api.types)} named types, {len(files)} files")


if __name__ == "__main__":
    main()
