# frozen_string_literal: true

require "minitest/autorun"
require "tmpdir"
require "graaf"

class GraafTest < Minitest::Test
  FIXTURES = File.expand_path("../../fixtures", __dir__)
  SOURCE = File.read("#{FIXTURES}/publish.graaf", encoding: "UTF-8")
  DAG = {schema: "Dag", document: "paths/ship.graaf"}.freeze

  def test_the_installed_gem_reads_both_graph_families
    assert_equal %w[Graph Dag Multigraph], Graaf.schemas
    {"Dag" => "publish", "Multigraph" => "network"}.each do |schema, file|
      graph = Graaf.load_file("#{FIXTURES}/#{file}.graaf", schema: schema)
      assert_equal JSON.parse(File.read("#{FIXTURES}/#{file}.json")), graph
      text = Graaf.format(graph, schema: schema)
      assert_equal graph, Graaf.parse(text, schema: schema)
    end
    graph = Graaf.load_file("#{FIXTURES}/required.graaf", schema: "Dag")
    assert_equal ["a.pass", "b.fail"], graph["nodes"][2]["requires"]
  end

  def test_the_caller_chooses_the_schema_and_completions_come_from_it
    assert_raises(Graaf::Error) { Graaf.parse(SOURCE) }
    assert Graaf.schema("Dag")["rules"]["acyclic"]
    assert_equal "Dag", Graaf.json_schema("Dag")["x-graaf"]["name"]
    assert_equal %w[pass fail fallback], Graaf.expected("Dag { a: Node a -fa", **DAG)["names"]
    assert_equal %w[link], Graaf.suggest_edges(schema: "Multigraph").map { |edge| edge["name"] }
    assert_nil Graaf.expected('Graph { a: Data("')
  end

  def test_analysis_and_policies_share_original_arrow_positions
    graph = Graaf.parse(SOURCE, **DAG)
    path = Graaf.shortest_path(graph, "review", "publish", **DAG)
    assert_equal ["review", "publish"], path["nodes"]
    assert_equal [0], path["edges"]
    assert_nil Graaf.shortest_path(graph, "review", "publish", selection: [1], **DAG)
    tree = Graaf.reachability_from(graph, "review", **DAG)
    assert Graaf.verify_reachability(graph, "review", tree, **DAG)
    refute Graaf.verify_reachability(graph, "review", {"tree_edges" => [1, 1]}, **DAG)
    claim = {"kind" => "arrival", "at" => "publish", "requires" => "review.pass"}
    assert_equal "proven", Graaf.prove(graph, claim, **DAG)["status"]
    assert_equal "unsupported", Graaf.prove(graph, claim, selection: [0], **DAG)["status"]
    assert Graaf.compare(graph, graph, claims: [claim], **DAG)["is_empty"]
  end

  def test_edits_preserve_comments_and_graph_errors_use_original_bytes
    text = "// 🚀\r\n#{SOURCE}"
    doc = Graaf.parse_with_spans(text, **DAG)
    assert doc["has_comments"]
    start, stop = doc["locations"]["nodes[1].requires"]
    assert_equal "review.pass", text.byteslice(start...stop)
    edits = [{"op" => "rename", "from" => "review", "to" => "audit"}]
    assert_equal text.gsub("review", "audit"), Graaf.edit(text, edits, **DAG)
    assert_equal text, Graaf.preview(text, doc["graph"], **DAG)["source"]
    error = assert_raises(Graaf::Error) { Graaf.parse(text.sub("-> explain", "-> explain -> publish"), **DAG) }
    assert_equal "paths/ship.graaf", error.document
    assert_equal "nodes[1].requires", error.path
    assert_equal [start, stop], error.span
    assert_equal 2, error.route.length
    doc["graph"]["edges"][0]["to"] = "missing"
    error = assert_raises(Graaf::Error) { Graaf.check(doc["graph"], **DAG) }
    assert_equal "edges[0].to", error.path
    assert_nil error.span
  end

  def test_duplicate_arrows_report_both_locations
    error = assert_raises(Graaf::Error) { Graaf.parse("Dag { entry: a a: Node b: Node a -> b a -fail-> b }", **DAG) }
    assert_equal "edges[0].to", error.conflict["path"]
    refute_equal error.span, error.conflict["span"]
  end

  def test_invalid_bytes_keep_the_file_and_byte_position
    Dir.mktmpdir do |dir|
      file = File.join(dir, "bad.graaf")
      prefix = "// 🚀\r\nGraph { entry: a a: Node "
      File.binwrite(file, prefix + "\xff}")
      error = assert_raises(Graaf::Error) { Graaf.load_file(file) }
      assert_equal file, error.document
      assert_equal "$", error.path
      assert_equal [prefix.bytesize, prefix.bytesize + 1], error.span
      missing = File.join(dir, "missing.graaf")
      assert_equal missing, assert_raises(Graaf::Error) { Graaf.load_file(missing) }.document
    end
  end

  def test_json_numbers_and_null_are_preserved
    graph = Graaf.parse("Graph { entry: a a: Data(18446744073709551615) b: Data(null) a -> b }")
    assert_equal 2**64 - 1, graph["nodes"][0]["kind"]["Data"]
    assert_equal({"Data" => nil}, graph["nodes"][1]["kind"])
    graph["meta"] = {"x" => Float::NAN}
    assert_raises(Graaf::Error) { Graaf.format(graph) }
  end

  def test_calls_can_share_the_compiled_reader
    jobs = 4.times.map do |i|
      Thread.new { Graaf.parse("Graph { entry: n#{i} n#{i}: Node }").fetch("entry") }
    end
    assert_equal %w[n0 n1 n2 n3], jobs.map(&:value)
  end

  def test_queries_and_changes_keep_the_checked_revisions_positions
    graph = Graaf.parse(SOURCE, **DAG)
    assert_equal graph, Graaf.check(graph, **DAG)
    assert_operator Graaf.index_bytes(graph, **DAG), :>, 0
    assert_equal "publish", Graaf.node_at(graph, 1, **DAG)
    assert_equal 1, Graaf.node_index(graph, "publish", **DAG)
    assert_equal [["pass"], ["fail"]], Graaf.outcomes(graph, **DAG)
    assert_equal %w[review publish explain], Graaf.reachable_from(graph, "review", **DAG)
    assert_equal({"node" => "explain", "edge" => 1}, Graaf.successors(graph, "review", **DAG).last)
    assert_equal [{"node" => "review", "edge" => 0}], Graaf.predecessors(graph, "publish", **DAG)
    assert Graaf.dominates(graph, "review", "review", "publish", **DAG)
    assert_nil Graaf.cycle(graph, **DAG)
    assert_empty Graaf.back_edges(graph, "review", **DAG)
    assert_equal 3, Graaf.strongly_connected_components(graph, **DAG).size
    assert_equal "review", Graaf.topological_order(graph, **DAG)["order"].first
    path = Graaf.simple_paths(graph, "review", "publish", 1, 1, **DAG).first
    start, stop = Graaf.edge_spans(SOURCE, path["edges"], **DAG).first
    assert_equal "review -pass-> publish", SOURCE.byteslice(start...stop)
    assert_equal 'nodes[1]["x.y"]', Graaf.field_path(["nodes", 1, "x.y"])
    assert_equal "review.pass", Graaf.requirement("review", "pass")
    assert Graaf.compare_by(graph, graph, "/id", **DAG)["is_empty"]
  end

  def test_editors_can_locate_and_print_fragments
    doc = Graaf.parse_with_spans(SOURCE, **DAG)
    start, stop = doc["arrows"][0]
    assert_equal "-pass->", SOURCE.byteslice(start...stop)
    at = Graaf.syntax_at(SOURCE, doc["locations"]["nodes[1].label"].first, **DAG)
    left, right = at.fetch("key")
    assert_equal "label", SOURCE.byteslice(left...right)
    assert_equal "review: Node", Graaf.node_text(doc["graph"]["nodes"][0])
    assert_equal "review -fail-> explain", Graaf.edge_text(doc["graph"]["edges"][1])
    assert_equal "null", Graaf.data_text(nil)
    assert Graaf.is_identifier("ship-2")
    assert_nil Graaf.resolve_field("limits")
    error = assert_raises(Graaf::Error) { Graaf.is_reserved("bad", "type") }
    assert_equal "field", error.path
    refute Graaf.supports_dot("link", schema: "Multigraph")
    assert_equal "outcome", Graaf.check_endpoints("pass", "Node", "Data")["role"]
    assert_equal({"node" => "review", "outcome" => "pass"}, Graaf.requirement_parts("review.pass"))
  end
end
