# frozen_string_literal: true

module Graaf
  # Inspect field names, edge roles and rules for a registered graph.
  def self.schema_for(name = "Graph") = SchemaInfo.new(name)

  class SchemaInfo
    attr_reader :fields, :ports

    def initialize(schema)
      @data = Host.request("schema", schema: schema)
      @fields = FieldSet.new(name, @data.fetch("fields"))
      @ports = @data.fetch("ports").map { |port| EdgeVariant.new(name, port) }
    end

    def suggest_edges(source_kind: nil, target_kind: nil)
      variants = Host.request("suggest_edges", schema: name, source_kind: source_kind, target_kind: target_kind)
      variants.map { |port| EdgeVariant.new(name, port) }
    end
  end

  class EdgeVariant
    def initialize(schema, data)
      @schema, @data = schema, data
    end

    def accepts_source(source_kind)
      Host.request("accepts_source", schema: @schema, kind: name, source_kind: source_kind)
    end

    def accepts_target(target_kind)
      Host.request("accepts_target", schema: @schema, kind: name, target_kind: target_kind)
    end

    def supports_dot
      Host.request("supports_dot", schema: @schema, kind: name)
    end

    def check(source_kind, target_kind)
      Host.request("check_endpoints", schema: @schema, kind: name, source_kind: source_kind, target_kind: target_kind)
      nil
    end
  end

  DeclaredMap = Data.define(:input, :output, :declaration)

  class FieldSet < Hash
    def initialize(schema, fields)
      super()
      @schema = schema
      fields.each { |key, record| self[key] = Declaration.new(schema, key, record) }
    end

    def resolve(field)
      map = Host.request("resolve_field", field: field, schema: @schema)
      return unless map

      DeclaredMap.new(map["input"], map["output"], Declaration.new(@schema, field, map["declaration"]))
    end
  end

  class Declaration
    def initialize(schema, field, data)
      @schema, @field, @data = schema, field, data
    end

    def is_reserved(key)
      Host.request("is_reserved", schema: @schema, field: @field, key: key)
    end
  end
end
