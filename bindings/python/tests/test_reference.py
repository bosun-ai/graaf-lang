"""The Rust-to-Python table is a contract with users of the installed package."""

import inspect
from pathlib import Path
import re
import unittest

import graaf_lang as graaf


class PublicApi(unittest.TestCase):
    def test_reference_calls_use_public_modules_and_the_right_receivers(self):
        owners = {
            "checked": graaf.Checked, "view": graaf.Analysis, "path": graaf.Path,
            "doc": graaf.Document, "edit": graaf.Edit, "preview": graaf.Preview,
            "syntax": graaf.format.Syntax, "tree": graaf.Reachability,
            "segment": graaf.Segment, "fact": graaf.Requirement,
            "info": graaf.SchemaInfo, "fields": graaf.FieldSet, "variant": graaf.EdgeVariant,
            "declaration": graaf.Declaration, "comparison": graaf.diff.Comparison,
            "policy": graaf.diff.Policy, "schema": graaf.Schema,
        }
        readme = (Path(__file__).parents[1] / "README.md").read_text(encoding="utf-8")
        calls = re.findall(r"^\| `[^`]+` \| `([^`]+)`", readme, re.M)
        self.assertIn("view.prove(claim)", calls)
        self.assertIn("schema.definition", calls)
        for call in calls:
            with self.subTest(call=call):
                path, opening, args = call.removesuffix(")").partition("(")
                root, *members = path.split(".")
                target = graaf if root == "graaf" else owners[root]
                for member in members:
                    target = getattr(target, member)
                if not opening:
                    self.assertIsInstance(target, property)
                    continue
                parts = args.split(", ") if args else []
                positional = [None] * (root != "graaf")  # unbound method
                positional.extend(None for arg in parts if "=" not in arg and arg != "*")
                named = {arg.split("=")[0]: None for arg in parts if "=" in arg}
                inspect.signature(target).bind(*positional, **named)
