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

    def test_schema_locations_are_independent_snapshots_of_immutable_byte_ranges(self):
        schema = graaf.Schema.from_str_at("map.schema.graaf", 'Schema { name: "Map" Town: Unit }')
        source = "// 🚉\nMap { a: Town }"
        read = schema.parse_with_spans("map.graaf", source)
        doc = graaf.Document.parse("map.graaf", source, schema=schema)
        locations = doc.locations()
        self.assertEqual(locations, read["locations"])
        for snapshot in (locations, read["locations"]):
            self.assertTrue(all(isinstance(span, tuple) for span in snapshot.values()))
            self.assertEqual(source.encode()[slice(*snapshot["nodes[0].id"])], b"a")
        locations.clear()
        self.assertEqual(doc.locations(), read["locations"])

    def test_a_checked_schema_file_supplies_typed_graphs_and_editor_hints(self):
        schema = graaf.Schema.load(FIXTURES / "library.schema.graaf")
        text = (FIXTURES / "library.graaf").read_text(encoding="utf-8")
        graph = schema.parse("library.graaf", text)
        self.assertEqual(graph["name"], "Library")
        self.assertEqual(graph["outgoing"][0], [{"node": 1, "edge": 0}])
        doc = graaf.Document.parse("library.graaf", text, schema=schema)
        self.assertEqual(doc.checked(), graph)
        where = doc.locations()["edges[0].relation.owns.since"]
        self.assertEqual(doc.source().encode()[slice(*where)], b"1968")
        edited = schema.definition
        edited["name"] = "Changed"
        self.assertEqual(graaf.Schema.from_json_at("new.json", edited).name, "Changed")
        self.assertEqual(schema.name, "Library")
        self.assertEqual(schema.suggest_edges(), ["owns"])
        self.assertEqual(schema.suggest_edges(source_kind="Author", target_kind="Book"), ["owns"])
        self.assertEqual(schema.suggest_edges(source_kind="Author", target_kind="Edition"), [])
        self.assertEqual(graph["nodes"][1]["payload"]["year"], 1968)
        self.assertEqual(graph["edges"][1]["payload"]["since"], 1971)
        self.assertEqual(schema.expected(text.split("-> book")[0] + "-> "), {"kind": "edgeTarget", "nodes": ["book"]})
        copy = graaf.Schema.from_json_at("copy.json", json.dumps(schema.definition))
        self.assertEqual(copy.parse("copy.graaf", schema.format("library.graaf", text)), graph)
        self.assertEqual(graaf.Schema.from_str_at("copy.schema.graaf", str(copy)).name, "Library")
        for bad, path, token in [
            (text.replace("-> book", "-> first"), "edges[0].relation", b"owns"),
            (text.replace("since: 1968", 'since: "1968"'), "edges[0].relation.owns.since", b'"1968"'),
        ]:
            with self.assertRaises(graaf.GraafError) as raised:
                schema.parse("bad.graaf", bad)
            error = raised.exception
            self.assertEqual((error.document, error.path), ("bad.graaf", path))
            self.assertEqual(bad.encode()[slice(*error.span)], token)
        with self.assertRaises(graaf.GraafError) as raised:
            graaf.Schema.from_str_at("bad.schema.graaf", str(copy).replace("-> Edition", "-> Typo"))
        self.assertEqual(raised.exception.path, "relations[1].to")

    def test_one_edit_request_keeps_local_ids_and_byte_ranges_for_parallel_arrows(self):
        from unittest.mock import patch
        from graaf_lang import _runtime

        text = "// café 🚀\r\n" + (FIXTURES / "network.graaf").read_text()
        doc = graaf.Document.parse("net.graaf", text, schema="Multigraph")
        edit = doc.edit()
        edit.rename("app", "application")
        with patch.object(_runtime, "_request", wraps=_runtime._request) as requests:
            updated = edit.apply()
            self.assertEqual(updated.checked().node_at(0), "application")
            self.assertIsNone(updated.checked().node_at(3))
            self.assertEqual(doc.checked().node_at(0), "app")
            spans = updated.edge_spans([1, 0, 1])
            self.assertEqual(spans, [updated.locations()[f"edges[{i}]"] for i in (1, 0, 1)])
            self.assertEqual(updated.edge_spans([]), [])
            self.assertIsInstance(spans[0], tuple)
            self.assertIn(b"line: 14", updated.source().encode()[slice(*spans[0])])
            self.assertEqual([json.loads(call.args[0])["op"] for call in requests.call_args_list], ["apply"])
        parsed = graaf.Document.parse("net.graaf", updated.source(), schema="Multigraph")
        self.assertEqual(updated.locations(), parsed.locations())
        self.assertEqual(updated.syntax().arrows, parsed.syntax().arrows)
        self.assertEqual(updated.syntax().comments, parsed.syntax().comments)
        self.assertTrue(updated.has_comments())
        with self.assertRaises(graaf.GraafError):
            updated.edit().disconnect(doc.edge(0))

    def test_invalid_positions_identify_the_document_and_failing_index(self):
        doc = graaf.Document.parse("steps.graaf", SOURCE, schema="Dag")
        for index in (-1, False, 0.5, "1", 1 << 64):
            with self.assertRaises(graaf.GraafError) as error:
                doc.checked().node_at(index)
            self.assertEqual((error.exception.document, error.exception.path), ("steps.graaf", "index"))
            with self.assertRaises(graaf.GraafError) as error:
                doc.edge_spans([0, index])
            self.assertEqual((error.exception.document, error.exception.path), ("steps.graaf", "edges[1]"))
        with self.assertRaises(graaf.GraafError) as error:
            doc.edge_spans([25])
        self.assertEqual(error.exception.path, "edges[25]")
        with self.assertRaises(graaf.GraafError) as error:
            graaf.Document.parse("", SOURCE, schema="Dag").edge_spans([25])
        self.assertEqual(error.exception.document, "<memory>")

    def test_graphs_outside_the_execution_model_and_multi_fact_orders(self):
        graph = graaf.from_file(FIXTURES / "network.graaf", schema="Multigraph").graph()
        self.assertEqual(graph, json.loads((FIXTURES / "network.json").read_text()))
        text = graaf.to_string(graph, schema="Multigraph")
        self.assertEqual(graaf.from_str(text, schema="Multigraph").graph(), graph)
        self.assertIsNone(graaf.schema_for("Multigraph").entry)
        flow = graaf.from_file(FIXTURES / "required.graaf", schema="Dag").graph()
        self.assertEqual(flow["nodes"][2]["requires"], ["a.pass", "b.fail"])
        self.assertEqual(graaf.from_str(graaf.to_string(flow, schema="Dag"), schema="Dag").graph(), flow)
        with self.assertRaises(graaf.GraafError) as caught:
            graaf.from_str("Dag { entry: a a: Node b: Node a -> b a -fail-> b }", schema="Dag")
        self.assertEqual(caught.exception.conflict["path"], "edges[0].to")
        self.assertNotEqual(caught.exception.span, caught.exception.conflict["span"])

    def test_graph_round_trip_through_an_installed_wheel(self):
        graph = graaf.from_file(FILE, schema="Dag").graph()
        self.assertEqual(graph, GRAPH)
        self.assertEqual(graaf.from_str(graaf.to_string(graph, schema="Dag"), schema="Dag").graph(), graph)
        self.assertEqual(graaf.from_str_at(str(FILE), SOURCE, schema="Dag").graph(), graph)
        self.assertEqual(graaf.schemas(), ["Graph", "Dag", "Multigraph"])
        self.assertTrue(graaf.schema_for("Dag").rules["acyclic"])
        self.assertEqual(graaf.schema_for("Dag").fields, {})
        self.assertFalse(graaf.schema_for().rules["acyclic"])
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
        edges = graaf.schema_for().ports
        self.assertEqual([edge.role for edge in edges], ["outcome", "outcome", "route"])
        self.assertEqual(edges[0].payload, "unit")
        self.assertEqual(edges[0].from_, [])
        self.assertEqual(graaf.expected("Graph { a: Node b: Node a -fail-> b"), {
            "kind": "edgeTarget", "nodes": ["a", "b"]
        })
        self.assertEqual(graaf.expected("Graph { a: Node a -fa"), {
            "kind": "edgeKind", "names": ["pass", "fail", "fallback"]
        })
        old = graaf.from_str("Graph { entry: a a: Node b: Node c: Node a.pass -> b.fail -> c }").graph()
        self.assertIn("a -pass-> b -fail-> c", graaf.to_string(old))

    def test_errors_identify_the_file_and_the_failing_route_in_utf8_bytes(self):
        source = SOURCE.replace("Publish", "🚀").replace("-> explain", "-> explain -> publish")
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "ship.graaf"
            source = source.replace("\n", "\r\n")
            file.write_bytes(source.encode("utf-8"))
            with self.assertRaises(graaf.GraafError) as raised:
                graaf.from_file(file, schema="Dag")
        error = raised.exception
        self.assertEqual(error.document, str(file))
        self.assertEqual(error.path, "nodes[1].requires")
        self.assertIn("review -fail-> explain -> publish", str(error))
        self.assertEqual(len(error.route), 2)
        self.assertIn(b"explain", source.encode()[slice(*error.route[0])])
        self.assertEqual(source.encode()[slice(*error.span)], b"review.pass")

    def test_format_checks_edits_and_rejects_non_json_numbers(self):
        graph = graaf.from_str(SOURCE, schema="Dag").graph()
        graph["edges"][1]["to"] = "missing"
        with self.assertRaises(graaf.GraafError) as raised:
            graaf.to_string(graph, schema="Dag", document="edits.graaf")
        self.assertEqual(raised.exception.document, "edits.graaf")
        self.assertEqual(raised.exception.path, "edges[1].to")
        with self.assertRaises(graaf.GraafError):
            graaf.to_string({**graph, "meta": {"x": float("inf")}})

    def test_host_schema_cannot_be_weakened_by_input(self):
        source = "Graph { entry: id id: Node id -> id }"
        self.assertEqual(graaf.from_str(source).graph()["entry"], "id")
        with self.assertRaises(graaf.GraafError):
            graaf.from_str(source, schema="Dag")
        with self.assertRaises(graaf.GraafError):
            graaf.from_str(source.replace("Graph", "Dag"), schema="Dag")

    def test_file_errors_keep_the_original_bytes_and_document(self):
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "invalid.graaf"
            prefix = 'Graph { entry: a a: Data("🚀\ufffd'.encode("utf-8")
            file.write_bytes(prefix + b'\xff") }')
            with self.assertRaises(graaf.GraafError) as raised:
                graaf.from_file(file)
            self.assertEqual(raised.exception.document, str(file))
            self.assertEqual(raised.exception.path, "$")
            self.assertEqual(raised.exception.span, (len(prefix), len(prefix) + 1))
        with self.assertRaises(graaf.GraafError) as raised:
            graaf.from_file("invalid\0file")
        self.assertEqual(raised.exception.document, "invalid\0file")

    def test_graph_errors_always_retain_the_original_path(self):
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "missing.graaf"
            with self.assertRaises(graaf.GraafError) as raised:
                graaf.from_file(file)
            self.assertEqual(raised.exception.document, str(file))
            self.assertEqual(raised.exception.path, "$")
        with self.assertRaises(graaf.GraafError) as raised:
            graaf.from_str("Graph { entry: a a: Node a -> typo }", document="demo.graaf")
        self.assertIn("demo.graaf: edges[0].to", str(raised.exception))
        self.assertEqual(str(raised.exception).count("demo.graaf"), 1)

    def test_json_numbers_and_null_survive_the_python_boundary(self):
        source = "Graph { entry: x x: Data(18446744073709551615) y: Data(null) x -> y }"
        graph = graaf.from_str(source).graph()
        self.assertEqual(graph["nodes"][0]["kind"], {"Data": 2**64 - 1})
        self.assertEqual(graph["nodes"][1]["kind"], {"Data": None})
        self.assertEqual(graaf.from_str(graaf.to_string(graph)).graph(), graph)

    def test_analysis_keeps_ids_and_edge_positions_through_the_native_module(self):
        checked, locations = graaf.from_str_with_spans(SOURCE, schema="Dag")
        self.assertEqual(checked.graph(), GRAPH)
        self.assertTrue(graaf.schemars.schema_for("Dag")["x-graaf"]["rules"]["acyclic"])
        schema = graaf.schema_for("Dag")
        self.assertEqual(schema.suggest_edges(), schema.ports)
        self.assertEqual(checked.node_at(1), "publish")
        view = checked.analysis()
        self.assertEqual(view.node("publish"), 1)
        self.assertGreater(checked.index_bytes(), 0)
        self.assertEqual(checked.outcomes(), [["pass"], ["fail"]])
        self.assertEqual(view.reachable_from("review"), ["review", "publish", "explain"])
        self.assertEqual(view.successors("review")[1], {"node": "explain", "edge": 1})
        self.assertEqual(view.predecessors("publish"), [{"node": "review", "edge": 0}])
        path = view.shortest_path("review", "publish")
        self.assertEqual(view.simple_paths("review", "publish", 1, 1), [path])
        self.assertTrue(view.dominates("review", "review", "publish"))
        self.assertIsNone(view.select([]).shortest_path("review", "publish"))
        self.assertEqual(view.select(lambda edge: edge.get("on") == "pass").successors("review"),
                         [{"node": "publish", "edge": 0}])
        self.assertEqual(view.select([0]).select([1]).successors("review"), [])
        doc = graaf.Document.parse(str(FILE), SOURCE, schema="Dag")
        self.assertEqual(doc.locations(), locations)
        spans = path.edge_spans(doc)
        self.assertEqual(spans, doc.edge_spans(path.edges))
        self.assertEqual(path.nodes, ["review", "publish"])
        self.assertEqual(spans, [locations["edges[0]"]])
        self.assertEqual(SOURCE.encode()[slice(*spans[0])], b"review -pass-> publish")
        self.assertEqual(view.topological_order()["order"][0], "review")
        self.assertEqual(len(view.strongly_connected_components()), 3)
        self.assertEqual(view.back_edges("review"), [])
        self.assertIsNone(view.cycle())

    def test_edits_and_policy_evidence_cross_the_native_boundary(self):
        checked = graaf.Checked.new(GRAPH, schema="Dag")
        tree = checked.reachability_from("review")
        self.assertTrue(tree.verify(checked, "review"))
        self.assertFalse(graaf.Reachability([1, 1]).verify(checked, "review"))
        fact = graaf.Requirement.new("review", "pass")
        claim = {"kind": "arrival", "at": "publish", "requires": fact}
        view = checked.analysis()
        self.assertEqual(view.prove(claim)["evidence"]["trace"]["outcomes"], ["pass"])
        self.assertEqual(view.select([0]).prove(claim)["status"], "unsupported")
        self.assertEqual(graaf.Segment.path(["nodes", 1, "x.y"]), 'nodes[1]["x.y"]')
        source = "// 🚀\r\n" + SOURCE
        doc = graaf.Document.parse(str(FILE), source, schema="Dag")
        self.assertTrue(doc.has_comments())
        edit = doc.edit()
        edit.set(["nodes", 1, "label"], "Ship")
        after = edit.apply()
        self.assertEqual(after.source(), source.replace("Publish", "Ship"))
        preview = doc.preview(after.checked().graph())
        self.assertFalse(preview.is_rewrite())
        self.assertEqual(preview.source(), after.source())
        report = graaf.diff.compare(checked, after.checked(), claims=[claim])
        self.assertEqual(report.policies()[0].after["status"], "proven")
        self.assertFalse(report.policies()[0].changed())
        self.assertFalse(report.is_empty())
        by_id = graaf.diff.compare_by(checked, after.checked(), "/id")
        self.assertEqual(by_id.changes(), report.changes())

    def test_checked_data_and_edits_are_confined_to_one_revision(self):
        doc = graaf.Document.parse(str(FILE), SOURCE, schema="Dag")
        raw = doc.checked().graph()
        raw["edges"][0]["to"] = "missing"
        self.assertEqual(doc.checked().graph(), GRAPH)
        with self.assertRaises(graaf.GraafError):
            graaf.Checked.new(raw, schema="Dag")
        old = doc.edge(0)
        other = graaf.Document.parse(str(FILE), SOURCE, schema="Dag")
        with self.assertRaises(graaf.GraafError) as caught:
            other.edit().disconnect(old)
        self.assertEqual(caught.exception.document, str(FILE))
        self.assertEqual(caught.exception.path, "edges[0]")
        self.assertFalse(hasattr(graaf, "prove"))
        self.assertFalse(hasattr(graaf, "compare"))

    def test_editors_can_locate_and_print_fragments(self):
        checked, fields, syntax = graaf.format.with_syntax(SOURCE, schema="Dag")
        self.assertIsInstance(syntax.body, tuple)
        start, stop = syntax.arrows[0]
        self.assertEqual(SOURCE.encode()[start:stop], b"-pass->")
        at = syntax.key_for(fields["nodes[1].label"][0])
        self.assertIsInstance(at, tuple)
        self.assertEqual(SOURCE.encode()[slice(*at)], b"label")
        self.assertEqual(graaf.format.node_text(checked.graph()["nodes"][0]), "review: Node")
        self.assertEqual(graaf.format.edge_text(checked.graph()["edges"][1]), "review -fail-> explain")
        self.assertEqual(graaf.format.data_text(None), "null")
        self.assertTrue(graaf.schema.is_identifier("ship-2"))
        self.assertIsNone(graaf.schema_for().fields.resolve("limits"))
        self.assertFalse(graaf.schema_for("Multigraph").ports[0].supports_dot())
        port = graaf.schema_for().ports[0]
        self.assertTrue(port.supports_dot())
        self.assertTrue(port.accepts_source("Node"))
        self.assertTrue(port.accepts_target("Data"))
        port.check("Node", "Data")
        fact = graaf.Requirement.from_str("review.pass")
        self.assertEqual((fact.node(), fact.port()), ("review", "pass"))

    def test_write_only_a_checked_graph_and_keep_literal_keys(self):
        import io

        checked = graaf.from_file(FILE, schema="Dag")
        output = io.StringIO()
        graaf.to_writer(output, checked.graph(), schema="Dag")
        self.assertEqual(graaf.from_str(output.getvalue(), schema="Dag").graph(), GRAPH)
        field = graaf.Segment("owner.name")
        key = field.push("nodes[0]")
        self.assertEqual(key, 'nodes[0]["owner.name"]')
        self.assertTrue(field.ends(key))
        self.assertFalse(graaf.Segment("name").ends(key))
        self.assertEqual(graaf.Requirements.from_str("review.pass"), "review.pass")
        bad = checked.graph()
        bad["edges"][0]["to"] = "missing"
        sink = io.StringIO()
        with self.assertRaises(graaf.GraafError) as caught:
            graaf.to_writer(sink, bad, schema="Dag", document=str(FILE))
        self.assertEqual(caught.exception.document, str(FILE))
        self.assertEqual(caught.exception.path, "edges[0].to")
        self.assertEqual(sink.getvalue(), "")
        self.assertEqual(list(checked.node_indices()), [0, 1, 2])
        self.assertEqual(list(checked.edge_indices()), [0, 1])
        self.assertEqual(checked.outgoing(0), list(enumerate(GRAPH["edges"], start=1)))
        self.assertEqual(checked.links_from(0), [{"node": 1, "edge": 0}, {"node": 2, "edge": 1}])

    def test_literal_segments_and_checked_facts_are_inputs_to_edits(self):
        doc = graaf.Document.parse("example.graaf", "Graph { entry: a a: Node with { label: \"a\" } }")
        path = [graaf.Segment("nodes"), 0, "label"]
        self.assertEqual(graaf.Segment.path(path), "nodes[0].label")
        edit = doc.edit()
        edit.set(path, "Start")
        updated = edit.apply().checked().graph()
        self.assertEqual(updated["nodes"][0]["label"], "Start")
        updated["nodes"].append({"id": "b", "kind": "Node", "requires": graaf.Requirement.new("a", "pass")})
        updated["edges"].append({"from": "a", "to": "b"})
        self.assertEqual(graaf.Checked.new(updated).graph()["nodes"][1]["requires"], "a.pass")


class SchemaComparisonTests(unittest.TestCase):
    def test_change_and_rejection_point_to_their_own_text(self):
        contract = (FIXTURES / "library.schema.graaf").read_text(encoding="utf-8")
        book = (FIXTURES / "library.graaf").read_text(encoding="utf-8").replace("Le Guin", "Lé Guin")
        narrow = contract.replace('year: "u32"', 'year: "u8"')
        before = graaf.Schema.from_str_at("old.graaf", contract)
        after, locations = graaf.Schema.from_str_with_spans("new.graaf", narrow)
        report = graaf.diff.compare_schemas(before, after, [
            {"document": "short.graaf", "source": book.replace("year: 1968", "year: 68")},
            {"document": "book.graaf", "source": book},
        ])
        [change] = report["changes"]
        self.assertEqual(change["subject"], "Book")
        path = change["after"]["path"]
        self.assertEqual(path, "kinds[1].definition.Record.year")
        self.assertIsInstance(locations[path], tuple)
        self.assertEqual(narrow.encode()[slice(*locations[path])], b'"u8"')
        short, original = report["documents"]
        self.assertEqual(short, {"document": "short.graaf"})
        self.assertNotIn("before", original)
        failure = original["after"]
        self.assertEqual(failure["path"], "nodes[1].kind.Book.year")
        self.assertIsInstance(failure["span"], tuple)
        self.assertEqual(book.encode()[slice(*failure["span"])], b"1968")
