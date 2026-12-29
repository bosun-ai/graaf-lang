"""Keep file paths, exact bytes and diagnostics at the Python boundary."""

from __future__ import annotations

import json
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


def _read(path: str | Path) -> str:
    try:
        return Path(path).read_bytes().decode("utf-8")
    except UnicodeDecodeError as error:
        raise GraafError(str(path), "$", "invalid UTF-8", (error.start, error.end)) from error
    except (OSError, ValueError) as error:
        raise GraafError(str(path), "$", str(error)) from error


def _call(op: str, *, schema: str = "Graph", document: str = "<memory>", **arguments: object) -> Any:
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
    if op == "parse_with_spans":
        value["locations"] = {key: tuple(span) for key, span in value["locations"].items()}
        value["body"] = tuple(value["body"])
        for name in ("arrows", "comments"):
            value[name] = [tuple(span) for span in value[name]]
    if op == "syntax_at":
        for name in ("key", "group_key"):
            if value[name] is not None:
                value[name] = tuple(value[name])
    if op == "edge_spans":
        return [tuple(span) for span in value]
    return value
