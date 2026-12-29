"""Checked by mypy against the installed package. The examples below never run."""

from typing import TYPE_CHECKING

import graaf_lang as graaf

if TYPE_CHECKING:
    flow: graaf.Dag = graaf.parse("Dag { entry: a a: Node }", schema="Dag")
    structural: graaf.Multigraph = graaf.parse("Multigraph { a: Node }", schema="Multigraph")
    where: graaf.Span = graaf.parse_with_spans("Graph { entry: a a: Node }")["body"]
    hint = graaf.expected("Graph { a: ")
    if hint and hint["kind"] == "requirement":
        names: list[str] = hint["nodes"]
    decision = graaf.prove(flow, {"kind": "acyclic"}, schema="Dag")
    if decision["status"] == "counterexample":
        path: graaf.Path = decision["trace"]["path"]
    # A spelling mistake in a schema or outcome should fail type checking.
    graaf.parse("Graph {}", schema="Typo")  # type: ignore[call-overload]
    flow["edges"].append({"from": "a", "to": "b", "on": "passs"})  # type: ignore[typeddict-item]
    # A structural graph has no entry or outcome. A claim needs its supporting fields.
    structural["entry"]  # type: ignore[typeddict-item]
    graaf.prove(flow, {"kind": "arrival", "at": "a"})  # type: ignore[arg-type]
    graaf.edit("Graph {}", [{"op": "disconnect", "index": "a"}])  # type: ignore[arg-type]
