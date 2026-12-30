# frozen_string_literal: true

module Graaf
  # A read-only source revision with independent copies of graph and locations.
  class SchemaDocument
    attr_reader :source

    def initialize(document, source, schema)
      @source = Host.utf8(source, document).dup.freeze
      @read = schema.parse_with_spans(document, @source)
    end

    def checked = Host.copy(@read.fetch("graph"))
    def locations = Host.copy(@read.fetch("locations"))
  end

  # A checked project schema, independent of the built-in catalog.
  class Schema
    def self.load(path)
      from_str_at(path.to_s, File.binread(path))
    rescue SystemCallError, ArgumentError => error
      raise Error.new(path.to_s, "$", error.message)
    end

    def self.json_source(value, document)
      value.is_a?(String) ? value : JSON.generate(value)
    rescue JSON::JSONError => error
      raise Error.new(document, "$", error.message)
    end
    private_class_method :json_source

    def initialize(definition)
      @definition = definition
    end
    private_class_method :new

    def name = @definition.fetch("name").dup

    # Return a copy suitable for editing or exchanging as JSON.
    def definition = Host.copy(@definition)

    # Check a project file and query its connections by their original positions.
    def analysis(document, source)
      text = Host.utf8(source, document).dup.freeze
      graph = parse(document, text).slice("edges")
      Analysis.new(graph, nil, document.dup.freeze, project: {source: text, definition: @definition})
    end
  end
end
