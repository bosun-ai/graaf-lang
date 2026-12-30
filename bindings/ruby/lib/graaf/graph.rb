# frozen_string_literal: true

module Graaf
  # Read text under a schema chosen by the caller.
  def self.from_str(source, schema: "Graph", document: "<memory>")
    graph = Host.request("parse", source: source, schema: schema, document: document)
    Checked.new(Host::Snapshot.new(graph), schema: schema, document: document)
  end

  # Label errors with the original path without opening a file.
  def self.from_str_at(document, source, schema: "Graph")
    from_str(source, schema: schema, document: document)
  end

  # Read a local UTF-8 document without translating line endings.
  def self.from_file(path, schema: "Graph")
    from_str_at(path.to_s, File.binread(path).force_encoding(Encoding::UTF_8), schema: schema)
  rescue SystemCallError, ArgumentError => error
    raise Error.new(path.to_s, "$", error.message)
  end

  # A graph checked by Rust. Use graph to get an independent editable copy.
  class Checked
    attr_reader :schema, :document

    def initialize(graph, schema: "Graph", document: "<memory>")
      @schema = schema.dup.freeze
      @document = document.dup.freeze
      @graph = if graph.is_a?(Host::Snapshot)
                 graph.value
               else
                 Host.request("check", graph: graph, schema: schema, document: document)
               end
    end

    def graph = Host.copy(@graph)
    def analysis = Analysis.new(@graph, @schema, @document)
    def node_indices = (0...@graph["nodes"].size).each
    def edge_indices = (0...@graph["edges"].size).each

    # A caller may change a returned ID without changing the checked graph.
    def node_at(index)
      unless Host.position?(index)
        raise Error.new(@document, "index", "expected a non-negative position that fits the reader")
      end
      @graph["nodes"][index]&.fetch("id")&.dup
    end

    # Pair each target position with the corresponding arrow.
    def outgoing(source)
      links_from(source).map { |link| [link["node"], Host.copy(@graph["edges"][link["edge"]])] }
    end

    # Build a tree that reaches every node from this ID.
    def reachability_from(root)
      Reachability.new(query("reachability_from", root: root).fetch("tree_edges"))
    end

    private

    def query(op, **args)
      Host.request(op, graph: @graph, schema: @schema, document: @document, **args)
    end
  end

  # A discovery tree suitable for independent verification.
  class Reachability
    attr_reader :tree_edges

    def initialize(tree_edges)
      @tree_edges = tree_edges
    end

    def verify(checked, root)
      Host.request("verify_reachability", graph: checked.graph, schema: checked.schema,
                   document: checked.document, root: root, tree: {tree_edges: tree_edges})
    end
  end

  # Queries keep the original arrow positions even on a selection.
  class Analysis
    def initialize(graph, schema, document, selection = nil, project: nil)
      @graph, @schema, @document, @selection = graph, schema, document, selection
      @project = project
    end

    # Narrow the current view by positions or by an arrow predicate.
    def select(indices = nil)
      edges = @graph["edges"]
      if block_given?
        indices = (@selection || edges.each_index).select { |i| yield Host.copy(edges[i]) }
      elsif indices
        indices.each_with_index do |i, position|
          next if i.is_a?(Integer) && i >= 0 && i < edges.length

          raise Error.new(@document, "selection[#{position}]", "unknown edge position")
        end
        indices = @selection ? @selection & indices : indices.uniq.sort
      end
      Analysis.new(@graph, @schema, @document, indices || @selection, project: @project)
    end

    private

    def query(op, paths: [], **args)
      input = @project ? @project.merge(query: op) : {graph: @graph}
      value = Host.request(@project ? "schema_analysis" : op, schema: @schema, document: @document,
                           selection: @selection, **input, **args)
      paths.each { |fields| value = as_path(value, fields) }
      value
    end

    # The generated method knows where its Rust result can contain a Path.
    def as_path(value, fields)
      return if value.nil?
      return Path.new(value.fetch("nodes"), value.fetch("edges")) if fields.empty?

      key, *rest = fields
      return value.map { |item| as_path(item, rest) } if key == "*"

      value[key] = as_path(value[key], rest) if value.is_a?(Hash) && value.key?(key)
      value
    end
  end

  # A checked node.outcome reference suitable for use in claims.
  class Requirement < String
    def initialize(node, outcome)
      super(Host.request("requirement", node: node, outcome: outcome))
      freeze
    end

    def self.from_str(reference)
      parts = Host.request("requirement_parts", reference: reference)
      new(parts.fetch("node"), parts.fetch("outcome"))
    end

    def node = partition(".").first
    def port = partition(".").last
  end

  # Keep keys containing dots separate from nested paths.
  class Segment
    def initialize(value)
      @value = value.is_a?(String) ? value.dup.freeze : value
    end

    # Preserve the JSON distinction between a literal key and a position.
    def to_json(*args) = @value.to_json(*args)
    def self.path(parts) = Host.request("field_path", parts: parts)
    def push(path) = Host.request("push", segment: @value, path: path)
    def ends(path) = Host.request("ends", segment: @value, path: path)
  end

  # Construct a requires value. Multiple facts use a nonempty array.
  module Requirements
    def self.from_str(value) = Host.request("requirements", value: value)
  end

  # Check the whole graph before sending any bytes to the writer.
  def self.to_writer(writer, graph, schema: "Graph", document: "<memory>")
    text = to_string(graph, schema: schema, document: document)
    raise IOError, "incomplete write" if writer.write(text) != text.bytesize
  rescue IOError, SystemCallError, EncodingError => error
    raise Error.new(document, "$", error.message)
  end
end
