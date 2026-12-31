"""Checked by mypy against the installed package. The examples below never run."""

from typing import TYPE_CHECKING

import graaf_lang as graaf

if TYPE_CHECKING:
    checked: graaf.Checked[graaf.Dag] = graaf.from_str("Dag { entry: a a: Node }", schema="Dag")
    structural: graaf.Multigraph = graaf.from_str("Multigraph { a: Node }", schema="Multigraph").graph()
    document = graaf.Document.parse("a.graaf", "Graph { entry: a a: Node }")
    where: graaf.Span = document.locations()["nodes[0]"]
    expected: graaf.Expected | None = graaf.expected("Graph { a: ")
    if expected and expected["kind"] == "requirement":
        names: list[str] = expected["nodes"]
    view: graaf.Analysis = checked.analysis()
    links: list[graaf.Link] = view.successors("a")
    decision = view.prove({"kind": "acyclic"})
    if decision["status"] == "counterexample":
        path: graaf.Path = decision["trace"]["path"]
    # A spelling mistake in a schema or outcome should fail type checking.
    graaf.from_str("Graph {}", schema="Typo")  # type: ignore[call-overload]
    checked.graph()["edges"].append({"from": "a", "to": "b", "on": "passs"})  # type: ignore[typeddict-item]
    # The Rust owners keep methods off the global module and wrong receivers.
    structural["entry"]  # type: ignore[typeddict-item]
    view.prove({"kind": "arrival", "at": "a"})  # type: ignore[arg-type]
    document.edit().disconnect(2)  # type: ignore[arg-type]
    graaf.prove  # type: ignore[attr-defined]
    checked.shortest_path  # type: ignore[attr-defined]

    path_parts: list[graaf.Segment | str | int] = [graaf.Segment("nodes"), 0, "label"]
    graaf.Segment.path(path_parts)
    document.edit().set(path_parts, "Start")

    library = graaf.Schema.load("library.schema.graaf")
    revised, declarations = graaf.Schema.from_str_with_spans("new.graaf", str(library))
    report: graaf.diff.SchemaComparison = graaf.diff.compare_schemas(
        library, revised, [{"document": "book.graaf", "source": "Library {}"}],
    )
    for edit in report["changes"]:
        if edit["change"] == "updated":
            span: graaf.Span = declarations[edit["after"]["path"]]
    graaf.diff.compare_schemas(library, revised, [{"source": "Library {}"}])  # type: ignore[typeddict-item]
    definition: graaf.SchemaDefinition = library.definition
    definition["kinds"].append({"name": "Page", "definition": {"Node": "u32"}})
    definition["kinds"].append({"name": "Bad", "definition": {"Node": "typo"}})  # type: ignore[typeddict-item]
    novel: graaf.GraphInstance = library.parse("novel.graaf", "Library {}")
    chapter: graaf.SchemaDocument = graaf.Document.parse("chapter.graaf", "Library {}", schema=library)
    location: graaf.Span = chapter.locations()["nodes[0].id"]
