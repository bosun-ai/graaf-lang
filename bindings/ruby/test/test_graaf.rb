# frozen_string_literal: true

require "minitest/autorun"
require "tmpdir"
require "graaf"

class GraafTest < Minitest::Test
  FIXTURES = File.expand_path("../../fixtures", __dir__)
  SOURCE = File.read("#{FIXTURES}/publish.graaf", encoding: "UTF-8")
  DAG = {schema: "Dag", document: "paths/ship.graaf"}.freeze

  def test_a_checked_schema_file_supplies_typed_graphs_and_editor_hints
    schema = Graaf::Schema.load("#{FIXTURES}/library.schema.graaf")
    text = File.read("#{FIXTURES}/library.graaf", encoding: "UTF-8")
    graph = schema.parse("library.graaf", text)
    assert_equal "Library", graph["name"]
    assert_equal [{"node" => 1, "edge" => 0}], graph["outgoing"].first
    doc = Graaf::Document.parse("library.graaf", text, schema: schema)
    assert_equal graph, doc.checked
    first, last = doc.locations.fetch("edges[0].relation.owns.since")
    assert_equal "1968", doc.source.byteslice(first...last)
    edited = schema.definition
    edited["name"] = "Changed"
    assert_equal "Changed", Graaf::Schema.from_json_at("new.json", edited).name
    assert_equal "Library", schema.name
    assert_equal ["owns"], schema.suggest_edges
    assert_equal ["owns"], schema.suggest_edges(source_kind: "Author", target_kind: "Book")
    assert_empty schema.suggest_edges(source_kind: "Author", target_kind: "Edition")
    assert_equal 1968, graph.dig("nodes", 1, "payload", "year")
    assert_equal 1971, graph.dig("edges", 1, "payload", "since")
    assert_equal({"kind" => "edgeTarget", "nodes" => ["book"]}, schema.expected(text.split("-> book").first + "-> "))
    copy = Graaf::Schema.from_json_at("copy.json", JSON.generate(schema.definition))
    assert_equal graph, copy.parse("copy.graaf", schema.format("library.graaf", text))
    assert_equal "Library", Graaf::Schema.from_str_at("copy.schema.graaf", copy.to_s).name
    bad = text.sub("-> book", "-> first")
    error = assert_raises(Graaf::Error) { schema.parse("bad.graaf", bad) }
    assert_equal "bad.graaf", error.document
    assert_equal "edges[0].relation", error.path
    assert_equal "owns", bad.byteslice(error.span.first...error.span.last)
    error = assert_raises(Graaf::Error) { schema.parse("bad.graaf", text.sub("since: 1968", 'since: "1968"')) }
    assert_equal "edges[0].relation.owns.since", error.path
    error = assert_raises(Graaf::Error) do
      Graaf::Schema.from_str_at("bad.schema.graaf", copy.to_s.sub("-> Edition", "-> Typo"))
    end
    assert_equal "relations[1].to", error.path
  end

  def test_edits_keep_private_ids_and_byte_positions_for_parallel_arrows
    parse = ->(text) { Graaf::Document.parse("net.graaf", text, schema: "Multigraph") }
    doc = parse.call("// café 🚀\r\n" + File.read("#{FIXTURES}/network.graaf"))
    edit = doc.edit
    edit.rename("app", "application")
    updated = edit.apply
    assert_equal "app", doc.checked.node_at(0)
    updated.checked.node_at(0).replace("external")
    assert_equal "application", updated.checked.node_at(0)
    assert_nil updated.checked.node_at(3)
    fresh = parse.call(updated.source)
    assert_equal fresh.locations, updated.locations
    assert_equal fresh.syntax.arrows, updated.syntax.arrows
    assert_equal fresh.syntax.comments, updated.syntax.comments
    assert updated.has_comments
    spans = updated.edge_spans([1, 0, 1])
    assert_equal [1, 0, 1].map { |i| fresh.locations["edges[#{i}]"] }, spans
    assert_includes updated.source.byteslice(spans.first[0]...spans.first[1]), "line: 14"
    spans.first[0] = 0
    assert_equal fresh.locations["edges[1]"], updated.edge_spans([1]).first
    refute_equal 0, spans.last[0]
    failure = assert_raises(Graaf::Error) { updated.checked.node_at(-1) }
    assert_equal ["net.graaf", "index"], [failure.document, failure.path]
    assert_equal "edges[1]", assert_raises(Graaf::Error) { updated.edge_spans([0, -1]) }.path
    assert_equal "edges[25]", assert_raises(Graaf::Error) { updated.edge_spans([25]) }.path
    assert_raises(Graaf::Error) { updated.edit.disconnect(doc.edge(0)) }
    unnamed = Graaf::Document.parse("", SOURCE, schema: "Dag")
    failure = assert_raises(Graaf::Error) { unnamed.checked.node_at(1 << 64) }
    assert_equal ["<memory>", "index"], [failure.document, failure.path]
    assert_equal "edges[0]", assert_raises(Graaf::Error) { unnamed.edge_spans([1 << 32]) }.path
  end

  def test_the_installed_gem_reads_both_graph_families
    assert_equal %w[Graph Dag Multigraph], Graaf.schemas
    {"Dag" => "publish", "Multigraph" => "network"}.each do |schema, file|
      graph = Graaf.from_file("#{FIXTURES}/#{file}.graaf", schema: schema).graph
      assert_equal JSON.parse(File.read("#{FIXTURES}/#{file}.json")), graph
      text = Graaf.to_string(graph, schema: schema)
      assert_equal graph, Graaf.from_str(text, schema: schema).graph
    end
    graph = Graaf.from_file("#{FIXTURES}/required.graaf", schema: "Dag").graph
    assert_equal ["a.pass", "b.fail"], graph["nodes"][2]["requires"]
  end

  def test_the_caller_chooses_the_schema_and_completions_come_from_it
    assert_raises(Graaf::Error) { Graaf.from_str(SOURCE) }
    assert Graaf.schema_for("Dag").rules["acyclic"]
    assert_equal "Dag", Graaf::Schemars.schema_for("Dag")["x-graaf"]["name"]
    assert_equal({ "kind" => "edgeTarget", "nodes" => %w[a b] }, Graaf.expected("Dag { a: Node b: Node a -fail-> b", **DAG))
    assert_equal %w[pass fail fallback], Graaf.expected("Dag { a: Node a -fa", **DAG)["names"]
    assert_equal %w[link], Graaf.schema_for("Multigraph").suggest_edges.map(&:name)
    assert_nil Graaf.expected('Graph { a: Data("')
  end

  def test_analysis_and_policies_share_original_arrow_positions
    checked = Graaf.from_str(SOURCE, **DAG)
    view = checked.analysis
    path = view.shortest_path("review", "publish")
    assert_equal ["review", "publish"], path.nodes
    assert_equal [0], path.edges
    assert_nil view.select([1]).shortest_path("review", "publish")
    tree = checked.reachability_from("review")
    assert tree.verify(checked, "review")
    refute Graaf::Reachability.new([1, 1]).verify(checked, "review")
    claim = {"kind" => "arrival", "at" => "publish", "requires" => "review.pass"}
    assert_equal "proven", view.prove(claim)["status"]
    assert_equal "unsupported", view.select([0]).prove(claim)["status"]
    report = Graaf::Diff.compare(checked, checked, claims: [claim])
    assert report.is_empty
    refute report.policies.first.changed
  end

  def test_edits_preserve_comments_and_graph_errors_use_original_bytes
    text = "// 🚀\r\n#{SOURCE}"
    doc = Graaf::Document.parse(DAG[:document], text, schema: "Dag")
    assert doc.has_comments
    start, stop = doc.locations["nodes[1].requires"]
    assert_equal "review.pass", text.byteslice(start...stop)
    edit = doc.edit
    edit.rename("review", "audit")
    assert_equal text.gsub("review", "audit"), edit.apply.source
    preview = doc.preview(doc.checked.graph)
    assert_equal text, preview.source
    refute preview.is_rewrite
    error = assert_raises(Graaf::Error) { Graaf.from_str(text.sub("-> explain", "-> explain -> publish"), **DAG) }
    assert_equal "paths/ship.graaf", error.document
    assert_equal "nodes[1].requires", error.path
    assert_equal [start, stop], error.span
    assert_equal 2, error.route.length
    graph = doc.checked.graph
    graph["edges"][0]["to"] = "missing"
    error = assert_raises(Graaf::Error) { Graaf::Checked.new(graph, **DAG) }
    assert_equal "edges[0].to", error.path
    assert_nil error.span
  end

  def test_duplicate_arrows_report_both_locations
    error = assert_raises(Graaf::Error) { Graaf.from_str("Dag { entry: a a: Node b: Node a -> b a -fail-> b }", **DAG) }
    assert_equal "edges[0].to", error.conflict["path"]
    refute_equal error.span, error.conflict["span"]
  end

  def test_invalid_bytes_keep_the_file_and_byte_position
    Dir.mktmpdir do |dir|
      file = File.join(dir, "bad.graaf")
      prefix = "// 🚀\r\nGraph { entry: a a: Node "
      File.binwrite(file, prefix + "\xff}")
      error = assert_raises(Graaf::Error) { Graaf.from_file(file) }
      assert_equal file, error.document
      assert_equal "$", error.path
      assert_equal [prefix.bytesize, prefix.bytesize + 1], error.span
      missing = File.join(dir, "missing.graaf")
      assert_equal missing, assert_raises(Graaf::Error) { Graaf.from_file(missing) }.document
    end
  end

  def test_json_numbers_and_null_are_preserved
    graph = Graaf.from_str("Graph { entry: a a: Data(18446744073709551615) b: Data(null) a -> b }").graph
    assert_equal 2**64 - 1, graph["nodes"][0]["kind"]["Data"]
    assert_equal({"Data" => nil}, graph["nodes"][1]["kind"])
    graph["meta"] = {"x" => Float::NAN}
    assert_raises(Graaf::Error) { Graaf.to_string(graph) }
  end

  def test_calls_can_share_the_compiled_reader
    jobs = 4.times.map do |i|
      Thread.new { Graaf.from_str("Graph { entry: n#{i} n#{i}: Node }").graph.fetch("entry") }
    end
    assert_equal %w[n0 n1 n2 n3], jobs.map(&:value)
  end

  def test_queries_and_changes_keep_the_checked_revisions_positions
    checked = Graaf.from_str(SOURCE, **DAG)
    view = checked.analysis
    assert_equal checked.graph, Graaf::Checked.new(checked.graph, **DAG).graph
    assert_operator checked.index_bytes, :>, 0
    assert_equal "publish", checked.node_at(1)
    assert_equal 1, view.node("publish")
    assert_equal [["pass"], ["fail"]], checked.outcomes
    assert_equal %w[review publish explain], view.reachable_from("review")
    assert_equal({"node" => "explain", "edge" => 1}, view.successors("review").last)
    assert_equal [{"node" => "review", "edge" => 0}], view.predecessors("publish")
    assert view.dominates("review", "review", "publish")
    assert_nil view.cycle
    assert_empty view.back_edges("review")
    assert_equal 3, view.strongly_connected_components.size
    assert_equal "review", view.topological_order["order"].first
    path = view.simple_paths("review", "publish", 1, 1).first
    start, stop = path.edge_spans(Graaf::Document.parse(DAG[:document], SOURCE, schema: "Dag")).first
    assert_equal "review -pass-> publish", SOURCE.byteslice(start...stop)
    assert_equal 'nodes[1]["x.y"]', Graaf::Segment.path(["nodes", 1, "x.y"])
    assert_equal "review.pass", Graaf::Requirement.new("review", "pass")
    assert Graaf::Diff.compare_by(checked, checked, "/id").is_empty
  end

  def test_keeps_the_checked_graph_and_revision_private
    doc = Graaf::Document.parse(DAG[:document], SOURCE, schema: "Dag")
    raw = doc.checked.graph
    raw["edges"][0]["to"].replace("missing")
    assert_equal "publish", doc.checked.graph["edges"][0]["to"]
    checked, spans = Graaf.from_str_with_spans(SOURCE, **DAG)
    assert_equal doc.locations, spans
    assert_equal checked.graph, Graaf.from_str_at(DAG[:document], SOURCE, schema: "Dag").graph
    view = checked.analysis
    assert_empty view.select([0]).select([1]).successors("review")
    assert_equal ["publish"], view.select { |e| e["on"] == "pass" }.successors("review").map { |l| l["node"] }
    other = Graaf::Document.parse(DAG[:document], SOURCE, schema: "Dag")
    error = assert_raises(Graaf::Error) { other.edit.disconnect(doc.edge(0)) }
    assert_equal "edges[0]", error.path
    assert_equal DAG[:document], error.document
    %i[parse check compare request prove].each { |name| refute_respond_to Graaf, name }
  end

  def test_editors_can_locate_and_print_fragments
    checked, locations, syntax = Graaf::Format.with_syntax(SOURCE, **DAG)
    start, stop = syntax.arrows[0]
    assert_equal "-pass->", SOURCE.byteslice(start...stop)
    left, right = syntax.key_for(locations["nodes[1].label"].first)
    assert_equal "label", SOURCE.byteslice(left...right)
    assert_equal "review: Node", Graaf::Format.node_text(checked.graph["nodes"][0])
    assert_equal "review -fail-> explain", Graaf::Format.edge_text(checked.graph["edges"][1])
    assert_equal "null", Graaf::Format.data_text(nil)
    assert Graaf::Schema.is_identifier("ship-2")
    assert_nil Graaf.schema_for.fields.resolve("limits")
    refute Graaf.schema_for("Multigraph").ports.first.supports_dot
    port = Graaf.schema_for.ports.first
    assert port.supports_dot
    assert port.accepts_source("Node")
    assert port.accepts_target("Data")
    port.check("Node", "Data")
    fact = Graaf::Requirement.from_str("review.pass")
    assert_equal ["review", "pass"], [fact.node, fact.port]
  end

  def test_a_writer_only_receives_checked_graphs
    require "stringio"

    checked = Graaf.from_str(SOURCE, **DAG)
    writer = StringIO.new
    Graaf.to_writer(writer, checked.graph, **DAG)
    assert_equal checked.graph, Graaf.from_str(writer.string, **DAG).graph
    field = Graaf::Segment.new("owner.name")
    key = field.push("nodes[0]")
    assert_equal 'nodes[0]["owner.name"]', key
    assert field.ends(key)
    assert_equal "review.pass", Graaf::Requirements.from_str("review.pass")
    bad = checked.graph
    bad["edges"][0]["to"] = "missing"
    writer = StringIO.new
    error = assert_raises(Graaf::Error) { Graaf.to_writer(writer, bad, **DAG) }
    assert_equal "edges[0].to", error.path
    assert_empty writer.string
    assert_equal [0, 1, 2], checked.node_indices.to_a
    assert_equal [0, 1], checked.edge_indices.to_a
    assert_equal checked.graph["edges"].each_with_index.map { |edge, i| [i + 1, edge] }, checked.outgoing(0)
    assert_equal [1, 2], checked.links_from(0).map { |link| link["node"] }
  end

  def test_reference_calls_are_public_under_the_documented_owner
    owners = {
      "checked" => Graaf::Checked, "view" => Graaf::Analysis, "path" => Graaf::Path,
      "doc" => Graaf::Document, "edit" => Graaf::Edit, "preview" => Graaf::Preview,
      "syntax" => Graaf::Format::Syntax, "tree" => Graaf::Reachability,
      "segment" => Graaf::Segment, "fact" => Graaf::Requirement,
      "info" => Graaf::SchemaInfo, "fields" => Graaf::FieldSet, "variant" => Graaf::EdgeVariant,
      "declaration" => Graaf::Declaration, "comparison" => Graaf::Diff::Comparison,
      "policy" => Graaf::Diff::Policy, "schema" => Graaf::Schema
    }
    root = Gem.loaded_specs["graaf-lang"]&.full_gem_path || File.expand_path("..", __dir__)
    readme = File.read(File.join(root, "README.md"), encoding: "UTF-8")
    calls = readme.scan(/^\| `[^`]+` \| `([^`]+)`/).flatten
    assert_includes calls, "view.prove(claim)"
    calls.each do |call|
      path, args = call.delete_suffix(")").split("(")
      owner, name = path.split(".")
      if owner.start_with?("Graaf")
        mod = owner.split("::").drop(1).reduce(Graaf) { |scope, part| scope.const_get(part, false) }
        assert_respond_to mod, name, call
      else
        assert owners.fetch(owner).public_method_defined?(name), call
      end
      refute_match(/[*=]/, args.to_s)
    end
  end

  def test_literal_segments_and_checked_facts_can_be_used_in_an_edit
    doc = Graaf::Document.parse("ship.graaf", SOURCE, schema: "Dag")
    path = [Graaf::Segment.new("nodes"), 1, "label"]
    assert_equal "nodes[1].label", Graaf::Segment.path(path)
    edit = doc.edit
    edit.set(path, "Ship")
    assert_equal "Ship", edit.apply.checked.graph.fetch("nodes")[1]["label"]

    graph = doc.checked.graph
    graph.fetch("nodes")[1]["requires"] = Graaf::Requirement.new("review", "pass")
    assert_equal doc.checked.graph, Graaf::Checked.new(graph, schema: "Dag").graph

    # Traversal cannot return the arrays inside a checked graph.
    [doc.checked.node_indices, doc.checked.edge_indices].each do |indices|
      result = indices.each { |i| i }
      result.clear if result.is_a?(Array)
    end
    assert_equal 3, doc.checked.graph["nodes"].size
    assert_equal 2, doc.checked.graph["edges"].size
  end

  def test_a_changed_field_and_the_book_it_breaks_are_located_in_their_own_text
    contract = File.read("#{FIXTURES}/library.schema.graaf", encoding: "UTF-8")
    book = File.read("#{FIXTURES}/library.graaf", encoding: "UTF-8").sub("Le Guin", "Lé Guin")
    narrow = contract.sub('year: "u32"', 'year: "u8"')
    before = Graaf::Schema.from_str_at("old.graaf", contract)
    after, locations = Graaf::Schema.from_str_with_spans("new.graaf", narrow)
    report = Graaf::Diff.compare_schemas(before, after, [
      {"document" => "short.graaf", "source" => book.sub("year: 1968", "year: 68")},
      {"document" => "book.graaf", "source" => book}
    ])
    change = report.fetch("changes").fetch(0)
    assert_equal "Book", change.fetch("subject")
    path = change.fetch("after").fetch("path")
    assert_equal "kinds[1].definition.Record.year", path
    start, stop = locations.fetch(path)
    assert_equal '"u8"', narrow.byteslice(start...stop)
    short, original = report.fetch("documents")
    assert_equal({"document" => "short.graaf"}, short)
    refute original.key?("before")
    failure = original.fetch("after")
    assert_equal "nodes[1].kind.Book.year", failure.fetch("path")
    start, stop = failure.fetch("span")
    assert_equal "1968", book.byteslice(start...stop)
  end
end
