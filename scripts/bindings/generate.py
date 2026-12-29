"""Regenerate the four Graaf packages from the Rust registry, or check for drift."""

import argparse
from pathlib import Path
import sys

import golang
import python_api
import ruby
import typescript
from contract import Contract, camel

ROOT = Path(__file__).resolve().parents[2]
PACKAGES = ROOT / "bindings"


def call(op, language):
    """Show positional arguments and the option names accepted by each guest."""
    name = op.name
    args = [key for key, _ in op.required]
    optional = [key for key, _ in op.optional]
    special = name in ("schemas", "schema", "json_schema")
    if name in ("schema", "json_schema"):
        args = ["name"]
    if language == "go":
        name = "engine." + golang.exported(name)
        args = ["ctx", *(camel(k) for k in args)]
        args.extend(camel(k) for k in optional if k != "selection")
        if not special:
            args.append("opts")
    elif language == "typescript":
        name = camel(name)
        args = [camel(k) for k in args]
        if not special:
            args.append("options?")
    elif language == "ruby":
        name = "Graaf." + name
        args.extend(f"{k}: nil" for k in optional)
    else:
        if name == "expected":
            args = ["prefix"]
        if optional:
            args.extend(["*", *(f"{k}=None" for k in optional)])
    if not args and language == "ruby":
        return name
    return f"{name}({', '.join(args)})"


def readme(api, language):
    path = PACKAGES / language / "README.md"
    marker = "<!-- Generated from the Rust registry by scripts/bindings/generate.py -->"
    yield path.read_text().split(marker)[0].rstrip()
    yield "\n" + marker
    filename, syntax = {
        "go": ("example/main.go", "go"),
        "python": ("examples/checkpoint.py", "python"),
        "ruby": ("example.rb", "ruby"),
        "typescript": ("example.mts", "ts"),
    }[language]
    example = (path.parent / filename).read_text().rstrip().expandtabs(4)
    yield "## Find a route around review\n"
    yield "The graph is a valid DAG. One shortcut lets a path reach `ship` without"
    yield "visiting `review`. A checkpoint claim finds that path.\n"
    yield f"```{syntax}\n{example}\n```\n"
    yield "The first check prints `start -> ship`. The second prints `proven`."
    if language == "go":
        yield "The selection keeps the first two arrows and leaves the original graph intact."
    else:
        yield "The edit removed only the third arrow, which has index 2."
    yield "\n## API reference\n"
    yield "Every operation uses the schema selected by the caller. The default is `Graph`."
    yield "Use `Dag` to require a reachable acyclic graph with unique endpoint pairs."
    yield "Use `Multigraph` for structural links, parallel edges and isolated nodes."
    yield "Node arguments are IDs. Edge indices start at zero and follow declaration order."
    yield "A selection keeps the specified edge indices. An empty selection keeps no arrows.\n"
    yield {
        "python": "For calls on a document or graph, add `schema=` and `document=` as keyword arguments.",
        "ruby": "For calls on a document or graph, add `schema:` and `document:` as keyword arguments.",
        "typescript": (
            "Pass `schema` and `document` in `options`. Queries also take `selection` there. "
            "For `suggestEdges`, pass `sourceKind` and `targetKind`. For `compare`, use `renames` and `claims`."
        ),
        "go": (
            "Set `Schema`, `Document` and an optional `Selection` on `opts`. "
            "A nil selection includes all arrows. Each call returns a result and an error."
        ),
    }[language] + "\n"
    yield "| Call | What it does |"
    yield "| --- | --- |"
    for op in api.operations:
        yield f"| `{call(op, language)}` | {op.doc} |"
    yield "\n[Writing Graaf](https://github.com/bosun-ai/graaf-lang/blob/main/docs/format.md) · " \
          "[Package guide](https://github.com/bosun-ai/graaf-lang/blob/main/docs/bindings.md) · " \
          "[MIT license](https://github.com/bosun-ai/graaf-lang/blob/main/LICENSE)"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if any generated file is stale")
    args = parser.parse_args()
    api = Contract()
    files = {
        "python/graaf_lang/_api.py": python_api.generate(api),
        "typescript/src/api.ts": typescript.generate(api),
        "go/api_generated.go": golang.generate(api),
        "ruby/lib/graaf/api.rb": ruby.generate(api),
        "ruby/sig/api.rbs": ruby.signatures(api),
    }
    for language in ("python", "typescript", "go", "ruby"):
        files[f"{language}/README.md"] = readme(api, language)
    stale = []
    for path, lines in files.items():
        dest = PACKAGES / path
        content = "\n".join(lines).rstrip() + "\n"
        if dest.exists() and dest.read_text() == content:
            continue
        if args.check:
            stale.append(path)
        else:
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(content)
    if stale:
        sys.exit("Run python3 scripts/bindings/generate.py to update " + ", ".join(stale))
    print(f"{len(api.operations)} operations, {len(api.types)} named types, {len(files)} files")


if __name__ == "__main__":
    main()
