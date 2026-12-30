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
      return SchemaDocument.new(document, source, schema) if schema.is_a?(Schema)

      origin = {document: document.dup.freeze, schema: schema.dup.freeze}.freeze
      text = Host.utf8(source, document).dup.freeze
      new(origin, text, Host.request("parse_with_spans", source: text, **origin))
    end

    def initialize(origin, source, located)
      @origin, @source, @located = origin, source.freeze, located
      @checked = Checked.new(Host::Snapshot.new(@located.fetch("graph")), **@origin)
      @revision = Object.new
    end
    private_class_method :new

    def locations = Host.copy(@located["locations"])
    def has_comments = @located["has_comments"]
    def into_parts = [source, checked, locations]
    def syntax = Format::Syntax.new(@source, @origin, @located)

    def edge_spans(edges)
      document = @origin[:document]
      raise Error.new(document, "edges", "expected a list of edge positions") unless edges.is_a?(Array)

      edges.each_with_index.map do |index, pos|
        unless Host.position?(index)
          raise Error.new(document, "edges[#{pos}]", "expected a non-negative position that fits the reader")
        end
        key = "edges[#{index}]"
        @located["locations"].fetch(key) { raise Error.new(document, key, "missing edge location") }.dup
      end
    end

    def edge(index)
      unless Host.position?(index) && index < @located["graph"]["edges"].length
        raise Error.new(@origin[:document], "edges[#{index}]", "unknown edge position")
      end
      Occurrence.new(@revision, index)
    end

    def edit = Edit.new(@source, @origin, @revision)

    # Format this revision and return a checked document with fresh positions.
    def format
      result = Host.request("format_document", source: @source, **@origin)
      REVISION.call(@origin, result.fetch("source"), result.fetch("located"))
    end

    def preview(target)
      value = Host.request("preview", graph: target, source: @source, **@origin)
      Preview.new(value["source"], value["is_rewrite"])
    end
  end

  # A checked candidate. A rewrite may discard comments.
  Preview = Data.define(:source, :is_rewrite)

  # Only construct a document after Rust has checked the whole revision.
  REVISION = Document.method(:new)
  private_constant :REVISION

  # Collect changes to one source revision.
  class Edit
    def initialize(source, origin, revision)
      @source, @origin, @revision = source, origin, revision
      @changes = []
    end

    # Check all changes together. The original source stays intact on failure.
    def apply
      result = Host.request("apply", source: @source, edits: @changes, **@origin)
      REVISION.call(@origin, result.fetch("source"), result.fetch("located"))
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
      attr_reader :body, :arrows, :comments, :statements, :strings

      def initialize(source, origin, located)
        @source, @origin = source, origin
        @body, @arrows, @comments, @statements, @strings =
          Host.copy(located.values_at("body", "arrows", "comments", "statements", "strings"))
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
