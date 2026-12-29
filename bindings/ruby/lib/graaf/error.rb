# frozen_string_literal: true

module Graaf
  # The document and field that failed. A span excludes its end byte.
  class Error < StandardError
    attr_reader :document, :path, :span, :route, :conflict

    def initialize(document, path, message, span: nil, route: [], conflict: nil)
      document = "<memory>" if document.to_s.empty?
      super("#{document}: #{path}: #{message}")
      @document = document
      @path = path
      @span = span
      @route = route
      @conflict = conflict
    end
  end
end
