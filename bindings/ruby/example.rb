require "graaf"

source = <<~GRAAF
  Dag {
      entry: start
      start: Node
      review: Node
      ship: Node
      start -> review -> ship
      start -> ship
  }
GRAAF
doc = Graaf::Document.parse("release.graaf", source, schema: "Dag")
claim = {"kind" => "checkpoint", "from" => "start", "through" => "review", "to" => "ship"}
verdict = doc.checked.analysis.prove(claim)
if verdict["status"] == "counterexample"
  start, stop = verdict.dig("trace", "path").edge_spans(doc).first
  puts doc.source.byteslice(start...stop)
end

edit = doc.edit
edit.disconnect(doc.edge(2))
fixed = edit.apply
puts fixed.checked.analysis.prove(claim)["status"]
