"""Write checked UTF-8 text to an open file or text buffer."""

from typing import TextIO

from . import _api as api
from ._runtime import GraafError


def to_writer(writer: TextIO, graph: api.Graph | api.Dag | api.Multigraph, *,
              schema: api.SchemaName = "Graph", document: str = "<memory>") -> None:
    """Check and format the whole graph before writing to a text stream."""
    text = api.format(graph, schema=schema, document=document)
    try:
        if writer.write(text) != len(text):
            raise OSError("incomplete write")
    except (OSError, ValueError) as error:
        raise GraafError(document, "$", str(error)) from error
