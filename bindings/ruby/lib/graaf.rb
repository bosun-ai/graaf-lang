# frozen_string_literal: true

require "json"
require "wasmtime"
require_relative "graaf/api"

# Read, edit and query typed Graaf graphs. All byte positions refer to UTF-8.
module Graaf
  # The document and field that failed. A span excludes its end byte.
  class Error < StandardError
    attr_reader :document, :path, :span, :route, :conflict

    def initialize(document, path, message, span: nil, route: [], conflict: nil)
      super("#{document}: #{path}: #{message}")
      @document = document
      @path = path
      @span = span
      @route = route
      @conflict = conflict
    end
  end

  # Only compiled code is shared. Each request gets fresh WASI memory and streams.
  ENGINE = Wasmtime::Engine.new
  READER = Wasmtime::Module.from_file(ENGINE, File.join(__dir__, "graaf/graaf.wasm"))
  LINKER = Wasmtime::Linker.new(ENGINE)
  Wasmtime::WASI::P1.add_to_linker_sync(LINKER)
  private_constant :ENGINE, :READER, :LINKER

  # Read a local UTF-8 document without translating line endings.
  def self.load_file(path, schema: "Graph")
    parse(File.binread(path).force_encoding(Encoding::UTF_8), schema: schema, document: path.to_s)
  rescue SystemCallError, ArgumentError => error
    raise Error.new(path.to_s, "$", error.message)
  end

  def self.request(op, schema: "Graph", document: "<memory>", **args)
    data = {op: op, document: document, schema: schema}
    data[:graph] = args.delete(:graph) if args.key?(:graph)
    data[:source] = utf8(args.delete(:source), document) if args.key?(:source)
    input = JSON.generate(data.merge(args: args))
    output = +""
    # The limit matches the guest address space. The buffer grows as bytes arrive.
    config = Wasmtime::WasiConfig.new
      .set_stdin_string(input)
      .set_stdout_buffer(output, (1 << 32) - 1)
    store = Wasmtime::Store.new(ENGINE, wasi_p1_config: config)
    LINKER.instantiate(store, READER).invoke("_start")
    reply = JSON.parse(output)
    if (failure = reply["error"])
      raise Error.new(failure["document"], failure["path"], failure["message"],
                      span: failure["span"], route: failure["route"], conflict: failure["conflict"])
    end
    reply.fetch("ok")
  rescue Wasmtime::Error, JSON::JSONError, EncodingError => error
    raise Error.new(document, "$", error.message)
  end

  def self.utf8(source, document)
    raise Error.new(document, "source", "expected Graaf text") unless source.is_a?(String)

    text = source.encoding == Encoding::UTF_8 ? source : source.dup.force_encoding(Encoding::UTF_8)
    return text if text.valid_encoding?

    # Account for bytes read ahead while locating the malformed sequence.
    decoder = Encoding::Converter.new("UTF-8", "UTF-16LE")
    remaining = text.dup
    decoder.primitive_convert(remaining, +"")
    _, _, _, invalid, read_ahead = decoder.primitive_errinfo
    stop = text.bytesize - remaining.bytesize - read_ahead.bytesize
    raise Error.new(document, "$", "invalid UTF-8", span: [stop - invalid.bytesize, stop])
  end
  private_class_method :request, :utf8
end
