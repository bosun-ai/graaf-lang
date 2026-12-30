"""Read, edit and check graphs written in plain text. Spans use UTF-8 byte offsets."""

from . import diff as diff, format as format, schema as schema, schemars as schemars
from .codegen.api import *
from .codegen.api import __all__ as _public, format as to_string
from ._document import Occurrence as Occurrence, Preview as Preview
from ._graph import Checked as Checked, Reachability as Reachability, Requirement as Requirement, Requirements as Requirements, Segment as Segment
from ._project import Schema as Schema, SchemaDocument as SchemaDocument
from ._runtime import GraafError as GraafError
from ._writer import to_writer as to_writer
from .schema import (
    Declaration as Declaration, EdgeVariant as EdgeVariant, FieldSet as FieldSet,
    SchemaInfo as SchemaInfo, schema_for as schema_for,
)

__all__ = [*_public, "diff", "format", "schema", "schemars", "to_string", "to_writer", "Requirements", "Occurrence", "Preview",
           "Checked", "Reachability", "Requirement", "Segment", "GraafError", "Declaration",
           "EdgeVariant", "FieldSet", "Schema", "SchemaDocument", "SchemaInfo", "schema_for"]
