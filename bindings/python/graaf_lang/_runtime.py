"""Keep file paths, exact bytes and diagnostics at the Python boundary."""

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import TYPE_CHECKING, Any

from ._native import request as _request

if TYPE_CHECKING:
    from .codegen.api import Conflict, Span


class GraafError(ValueError):
    """The failing document, field, optional span and counterexample route."""

    def __init__(
        self,
        document: str,
        path: str,
        message: str,
        span: Span | None = None,
        route: tuple[Span, ...] = (),
        conflict: Conflict | None = None,
    ):
        document = document or "<memory>"
        super().__init__(f"{document}: {path}: {message}")
        self.document = document
        self.path = path
        self.message = message
        self.span = (span[0], span[1]) if span is not None else None
        self.route = tuple((start, end) for start, end in route)
        self.conflict = conflict
        if conflict is not None and conflict["span"] is not None:
            start, end = conflict["span"]
            conflict["span"] = (start, end)


def _is_position(index: int) -> bool:
    """A position must fit Rust's unsigned pointer size in the native extension."""
    return type(index) is int and 0 <= index <= 2 * sys.maxsize + 1


def _read(path: str | Path) -> str:
    try:
        return Path(path).read_bytes().decode("utf-8")
    except UnicodeDecodeError as error:
        raise GraafError(str(path), "$", "invalid UTF-8", (error.start, error.end)) from error
    except (OSError, ValueError) as error:
        raise GraafError(str(path), "$", str(error)) from error


def _call(op: str, *, schema: str | None = "Graph", document: str = "<memory>", **arguments: object) -> Any:
    data = {key: arguments.pop(key) for key in ("source", "graph") if key in arguments}
    try:
        body = json.dumps(
            dict(op=op, schema=schema, document=document, args=arguments, **data),
            allow_nan=False, ensure_ascii=False, separators=(",", ":"),
        )
        result = json.loads(_request(body))
    except (ValueError, TypeError, RecursionError) as error:
        raise GraafError(document, "$", str(error)) from error
    if "error" in result:
        raise GraafError(**result["error"])
    value = result["ok"]
    if op.endswith("_with_spans") or op == "apply":
        located = value["located"] if op == "apply" else value
        located["locations"] = {key: tuple(span) for key, span in located["locations"].items()}
        if "body" in located:
            located["body"] = tuple(located["body"])
            for name in ("arrows", "comments"):
                located[name] = [tuple(span) for span in located[name]]
    if op == "schema_compare":
        for check in value["documents"]:
            for side in ("before", "after"):
                if (diagnostic := check.get(side)) is None:
                    continue
                if diagnostic["span"] is not None:
                    diagnostic["span"] = tuple(diagnostic["span"])
                diagnostic["route"] = [tuple(span) for span in diagnostic["route"]]
                if (conflict := diagnostic.get("conflict")) and conflict["span"] is not None:
                    conflict["span"] = tuple(conflict["span"])
    if op == "syntax_at":
        for name in ("key", "group_key"):
            if value[name] is not None:
                value[name] = tuple(value[name])
    return value
