# frozen_string_literal: true

module Graaf
  # Pair a checked graph with the byte ranges of its fields.
  def self.from_str_with_spans(source, schema: "Graph", document: "<memory>")
    doc = Document.parse(document, source, schema: schema)
    [doc.checked, doc.locations]
  end

  # One arrow identified by both its source revision and position.
  class Occurrence
    def initialize(revision, index)
      @revision, @index = revision, index
      freeze
    end

    def index_for(revision, document)
      return @index if @revision.equal?(revision)

      raise Error.new(document, "edges[#{@index}]", "arrow belongs to another revision")
    end
  end

  # A single checked source revision.
  class Document
    attr_reader :source, :checked

    def self.parse(document, source, schema: "Graph")
      new(document, source, schema)
    end

    def initialize(document, source, schema)
      @origin = {document: document.dup.freeze, schema: schema.dup.freeze}.freeze
      @source = Host.utf8(source, document).dup.freeze
      @located = Host.request("parse_with_spans", source: @source, **@origin)
      @checked = Checked.new(Host::Snapshot.new(@located.fetch("graph")), **@origin)
      @revision = Object.new
    end
    private_class_method :new

    def locations = Host.copy(@located["locations"])
    def has_comments = @located["has_comments"]
    def into_parts = [source, checked, locations]
    def syntax = Format::Syntax.new(@source, @origin, @located)

    def edge_spans(edges)
      Host.request("edge_spans", source: @source, edges: edges, **@origin)
    end

    def edge(index)
      unless index.is_a?(Integer) && index >= 0 && index < @located["graph"]["edges"].length
        raise Error.new(@origin[:document], "edges[#{index}]", "unknown edge position")
      end
      Occurrence.new(@revision, index)
    end

    def edit = Edit.new(@source, @origin, @revision)

    def preview(target)
      value = Host.request("preview", graph: target, source: @source, **@origin)
      Preview.new(value["source"], value["is_rewrite"])
    end
  end

  # A checked candidate. A rewrite may discard comments.
  Preview = Data.define(:source, :is_rewrite)

  # Collect changes to one source revision.
  class Edit
    def initialize(source, origin, revision)
      @source, @origin, @revision = source, origin, revision
      @changes = []
    end

    # Check all changes together. The original source stays intact on failure.
    def apply
      text = Host.request("edit", source: @source, edits: @changes, **@origin)
      Document.parse(@origin[:document], text, schema: @origin[:schema])
    end

    private

    def index(occurrence)
      occurrence.index_for(@revision, @origin[:document])
    end

    def push(**change)
      @changes << Host.copy(change)
      nil
    end
  end

  module Format
    # Return the checked graph, field ranges and syntax together.
    def self.with_syntax(source, schema: "Graph", document: "<memory>")
      doc = Document.parse(document, source, schema: schema)
      [doc.checked, doc.locations, doc.syntax]
    end

    # Token positions are UTF-8 bytes with exclusive ends.
    class Syntax
      attr_reader :body, :arrows, :comments

      def initialize(source, origin, located)
        @source, @origin = source, origin
        @body, @arrows, @comments = Host.copy(located.values_at("body", "arrows", "comments"))
      end

      def key_for(index) = token(index)["key"]
      def group_key(index) = token(index)["group_key"]
      def declaration(index) = token(index)["declaration"]

      private

      def token(index)
        Host.request("syntax_at", source: @source, index: index, **@origin)
      end
    end
  end
end
