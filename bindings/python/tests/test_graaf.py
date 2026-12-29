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
        self.assertEqual(graaf.format(graph, schema="Dag"), graaf.dumps(graph, schema="Dag"))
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

    def test_analysis_keeps_ids_and_edge_positions_through_the_native_module(self):
        opts = {"schema": "Dag"}
        doc = graaf.parse_with_spans(SOURCE, **opts)
        self.assertEqual(doc["graph"], GRAPH)
        self.assertEqual(graaf.check(GRAPH, **opts), GRAPH)
        self.assertTrue(graaf.json_schema("Dag")["x-graaf"]["rules"]["acyclic"])
        self.assertEqual(graaf.suggest_edges(**opts), graaf.schema("Dag")["ports"])
        self.assertEqual(graaf.node_at(GRAPH, 1, **opts), "publish")
        self.assertEqual(graaf.node_index(GRAPH, "publish", **opts), 1)
        self.assertGreater(graaf.index_bytes(GRAPH, **opts), 0)
        self.assertEqual(graaf.outcomes(GRAPH, **opts), [["pass"], ["fail"]])
        self.assertEqual(graaf.reachable_from(GRAPH, "review", **opts), ["review", "publish", "explain"])
        self.assertEqual(graaf.successors(GRAPH, "review", **opts)[1], {"node": "explain", "edge": 1})
        self.assertEqual(graaf.predecessors(GRAPH, "publish", **opts), [{"node": "review", "edge": 0}])
        path = graaf.shortest_path(GRAPH, "review", "publish", **opts)
        self.assertEqual(graaf.simple_paths(GRAPH, "review", "publish", 1, 1, **opts), [path])
        self.assertTrue(graaf.dominates(GRAPH, "review", "review", "publish", **opts))
        self.assertIsNone(graaf.shortest_path(GRAPH, "review", "publish", selection=[], **opts))
        spans = graaf.edge_spans(SOURCE, path["edges"], **opts)
        self.assertEqual(spans, [doc["locations"]["edges[0]"]])
        self.assertEqual(SOURCE.encode()[slice(*spans[0])], b"review -pass-> publish")
        self.assertEqual(graaf.topological_order(GRAPH, **opts)["order"][0], "review")
        self.assertEqual(len(graaf.strongly_connected_components(GRAPH, **opts)), 3)
        self.assertEqual(graaf.back_edges(GRAPH, "review", **opts), [])
        self.assertIsNone(graaf.cycle(GRAPH, **opts))

    def test_edits_and_policy_evidence_cross_the_native_boundary(self):
        opts = {"schema": "Dag"}
        tree = graaf.reachability_from(GRAPH, "review", **opts)
        self.assertTrue(graaf.verify_reachability(GRAPH, "review", tree, **opts))
        self.assertFalse(graaf.verify_reachability(GRAPH, "review", {"tree_edges": [1, 1]}, **opts))
        fact = graaf.requirement("review", "pass")
        claim = {"kind": "arrival", "at": "publish", "requires": fact}
        self.assertEqual(graaf.prove(GRAPH, claim, **opts)["evidence"]["trace"]["outcomes"], ["pass"])
        self.assertEqual(graaf.prove(GRAPH, claim, selection=[0], **opts)["status"], "unsupported")
        self.assertEqual(graaf.field_path(["nodes", 1, "x.y"]), 'nodes[1]["x.y"]')
        source = "// 🚀\r\n" + SOURCE
        updated = graaf.edit(source, [{"op": "set", "path": ["nodes", 1, "label"], "value": "Ship"}], **opts)
        self.assertEqual(updated, source.replace("Publish", "Ship"))
        after = graaf.parse(updated, **opts)
        self.assertEqual(graaf.preview(source, after, **opts), {"source": updated, "is_rewrite": False})
        report = graaf.compare(GRAPH, after, claims=[claim], **opts)
        self.assertEqual(report["policies"][0]["after"]["status"], "proven")
        self.assertEqual(graaf.compare_by(GRAPH, after, "/id", **opts)["changes"], report["changes"])

    def test_editors_can_locate_and_print_fragments(self):
        doc = graaf.parse_with_spans(SOURCE, schema="Dag")
        self.assertIsInstance(doc["body"], tuple)
        start, stop = doc["arrows"][0]
        self.assertEqual(SOURCE.encode()[start:stop], b"-pass->")
        at = graaf.syntax_at(SOURCE, doc["locations"]["nodes[1].label"][0], schema="Dag")
        self.assertIsInstance(at["key"], tuple)
        self.assertEqual(SOURCE.encode()[slice(*at["key"])], b"label")
        self.assertEqual(graaf.node_text(doc["graph"]["nodes"][0]), "review: Node")
        self.assertEqual(graaf.edge_text(doc["graph"]["edges"][1]), "review -fail-> explain")
        self.assertEqual(graaf.data_text(None), "null")
        self.assertTrue(graaf.is_identifier("ship-2"))
        self.assertIsNone(graaf.resolve_field("limits"))
        with self.assertRaises(graaf.GraafError) as caught:
            graaf.is_reserved("bad", "type")
        self.assertEqual(caught.exception.path, "field")
        self.assertFalse(graaf.supports_dot("link", schema="Multigraph"))
        self.assertEqual(graaf.check_endpoints("pass", "Node", "Data")["role"], "outcome")
        self.assertEqual(graaf.requirement_parts("review.pass"), {"node": "review", "outcome": "pass"})
