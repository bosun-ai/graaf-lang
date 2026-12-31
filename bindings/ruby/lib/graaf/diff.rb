# frozen_string_literal: true

module Graaf
  # Compare checked revisions. Claims and renames refer to the first graph.
  module Diff
    # A claim and its outcomes before and after the edit.
    Policy = Data.define(:claim, :before, :after) do
      def changed = before["status"] != after["status"]
    end

    # Structural changes and policy decisions from one comparison.
    class Comparison
      attr_reader :changes, :policies, :is_empty

      def initialize(result)
        @changes = result.fetch("changes")
        @policies = result.fetch("policies").map do |value|
          Policy.new(value["claim"], value["before"], value["after"])
        end
        @is_empty = result.fetch("is_empty")
        @summary = result.fetch("summary")
      end

      def to_s = @summary
    end

    # Compare declarations and check the supplied documents under both schemas.
    def self.compare_schemas(before, after, documents)
      Host.request("schema_compare", schema: nil, before: before.definition, after: after.definition, documents: documents)
    end

    def self.compare(before, after, renames: nil, claims: nil)
      pair("compare", before, after, renames: renames, claims: claims)
    end

    # Match nodes by a JSON pointer to a unique string, for example /meta/key.
    def self.compare_by(before, after, identity)
      pair("compare_by", before, after, identity: identity)
    end

    def self.pair(op, before, after, **options)
      if before.schema != after.schema
        raise Error.new(after.document, "schema", "comparisons require the same schema")
      end

      result = Host.request(op, graph: before.graph, after: after.graph,
                        schema: before.schema, document: before.document, **options)
      Comparison.new(result)
    end
    private_class_method :pair
  end
end
