import json
from pathlib import Path
import tempfile
import unittest

import graaf_lang as graaf


FIXTURES = Path(__file__).resolve().parents[2] / "fixtures"
FILE = FIXTURES / "publish.graaf"
SOURCE = FILE.read_text(encoding="utf-8")
GRAPH = json.loads((FIXTURES / "publish.json").read_text(encoding="utf-8"))


class PackageTests(unittest.TestCase):
    def test_graphs_outside_the_execution_model_and_multi_fact_orders(self):
        graph = graaf.load(FIXTURES / "network.graaf", schema="Multigraph")
        self.assertEqual(graph, json.loads((FIXTURES / "network.json").read_text()))
        text = graaf.dumps(graph, schema="Multigraph")
        self.assertEqual(graaf.loads(text, schema="Multigraph"), graph)
        self.assertIsNone(graaf.schema("Multigraph")["entry"])
        flow = graaf.load(FIXTURES / "required.graaf", schema="Dag")
        self.assertEqual(flow["nodes"][2]["requires"], ["a.pass", "b.fail"])
        self.assertEqual(graaf.loads(graaf.dumps(flow, schema="Dag"), schema="Dag"), flow)
        with self.assertRaises(graaf.GraafError) as caught:
            graaf.loads("Dag { entry: a a: Node b: Node a -> b a -fail-> b }", schema="Dag")
        self.assertEqual(caught.exception.conflict["path"], "edges[0].to")
        self.assertNotEqual(caught.exception.span, caught.exception.conflict["span"])

    def test_graph_round_trip_through_an_installed_wheel(self):
        graph = graaf.load(FILE, schema="Dag")
        self.assertEqual(graph, GRAPH)
        self.assertEqual(graaf.loads(graaf.dumps(graph, schema="Dag"), schema="Dag"), graph)
        self.assertEqual(graaf.schemas(), ["Graph", "Dag", "Multigraph"])
        self.assertTrue(graaf.schema("Dag")["rules"]["acyclic"])
        self.assertEqual(graaf.schema("Dag")["fields"], {})
        self.assertFalse(graaf.schema()["rules"]["acyclic"])
        self.assertEqual(graaf.expected("Dag { entry: a a: Node b: Node requires a.", schema="Dag"), {"kind": "outcome"})
        self.assertEqual(graaf.expected("Graph { check: "), {"kind": "nodeKind", "field": "check"})
        self.assertEqual(graaf.expected("Graph { node check: "), {"kind": "nodeKind"})
        self.assertEqual(graaf.expected("Graph { a: Data { first: 1 sec"), {
            "kind": "key", "path": "nodes[0].kind.Data", "excluded": ["first"],
        })
        self.assertEqual(graaf.expected("Graph { a: Data { first: "), {
            "kind": "value", "path": "nodes[0].kind.Data.first",
        })
        self.assertIsNone(graaf.expected('Graph { a: Data("'))

    def test_edge_vocabulary_comes_from_the_host(self):
        edges = graaf.schema()["ports"]
        self.assertEqual([edge["role"] for edge in edges], ["outcome", "outcome", "route"])
        self.assertEqual(edges[0]["payload"], "unit")
        self.assertEqual(edges[0]["from"], [])
        self.assertEqual(graaf.expected("Graph { a: Node a -fa"), {
            "kind": "edgeKind", "names": ["pass", "fail", "fallback"]
        })
        old = graaf.loads("Graph { entry: a a: Node b: Node c: Node a.pass -> b.fail -> c }")
        self.assertIn("a -pass-> b -fail-> c", graaf.dumps(old))

    def test_errors_identify_the_file_and_the_failing_route_in_utf8_bytes(self):
        source = SOURCE.replace("Publish", "🚀").replace("-> explain", "-> explain -> publish")
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "ship.graaf"
            source = source.replace("\n", "\r\n")
            file.write_bytes(source.encode("utf-8"))
            with self.assertRaises(graaf.GraafError) as raised:
                graaf.load(file, schema="Dag")
        error = raised.exception
        self.assertEqual(error.document, str(file))
        self.assertEqual(error.path, "nodes[1].requires")
        self.assertIn("review -fail-> explain -> publish", str(error))
        self.assertEqual(len(error.route), 2)
        self.assertIn(b"explain", source.encode()[slice(*error.route[0])])
        self.assertEqual(source.encode()[slice(*error.span)], b"review.pass")

    def test_format_checks_edits_and_rejects_non_json_numbers(self):
        graph = graaf.loads(SOURCE, schema="Dag")
        graph["edges"][1]["to"] = "missing"
        with self.assertRaises(graaf.GraafError) as raised:
            graaf.dumps(graph, schema="Dag", document="edits.graaf")
        self.assertEqual(raised.exception.document, "edits.graaf")
        self.assertEqual(raised.exception.path, "edges[1].to")
        with self.assertRaises(graaf.GraafError):
            graaf.dumps({**graph, "meta": {"x": float("inf")}})

    def test_host_schema_cannot_be_weakened_by_input(self):
        source = "Graph { entry: id id: Node id -> id }"
        self.assertEqual(graaf.loads(source)["entry"], "id")
        with self.assertRaises(graaf.GraafError):
            graaf.loads(source, schema="Dag")
        with self.assertRaises(graaf.GraafError):
            graaf.loads(source.replace("Graph", "Dag"), schema="Dag")

    def test_file_errors_keep_the_original_bytes_and_document(self):
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "invalid.graaf"
            prefix = 'Graph { entry: a a: Data("🚀\ufffd'.encode("utf-8")
            file.write_bytes(prefix + b'\xff") }')
            with self.assertRaises(graaf.GraafError) as raised:
                graaf.load(file)
            self.assertEqual(raised.exception.document, str(file))
            self.assertEqual(raised.exception.path, "$")
            self.assertEqual(raised.exception.span, (len(prefix), len(prefix) + 1))
        with self.assertRaises(graaf.GraafError) as raised:
            graaf.load("invalid\0file")
        self.assertEqual(raised.exception.document, "invalid\0file")

    def test_graph_errors_always_retain_the_original_path(self):
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "missing.graaf"
            with self.assertRaises(graaf.GraafError) as raised:
                graaf.load(file)
            self.assertEqual(raised.exception.document, str(file))
            self.assertEqual(raised.exception.path, "$")
        with self.assertRaises(graaf.GraafError) as raised:
            graaf.loads("Graph { entry: a a: Node a -> typo }", document="demo.graaf")
        self.assertIn("demo.graaf: edges[0].to", str(raised.exception))
        self.assertEqual(str(raised.exception).count("demo.graaf"), 1)

    def test_json_numbers_and_null_survive_the_python_boundary(self):
        source = "Graph { entry: x x: Data(18446744073709551615) y: Data(null) x -> y }"
        graph = graaf.loads(source)
        self.assertEqual(graph["nodes"][0]["kind"], {"Data": 2**64 - 1})
        self.assertEqual(graph["nodes"][1]["kind"], {"Data": None})
        self.assertEqual(graaf.loads(graaf.dumps(graph)), graph)
