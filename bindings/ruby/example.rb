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
graph = Graaf.parse(source, schema: "Dag")
claim = {"kind" => "checkpoint", "from" => "start", "through" => "review", "to" => "ship"}
verdict = Graaf.prove(graph, claim, schema: "Dag")
if verdict["status"] == "counterexample"
  puts verdict.dig("trace", "path", "nodes").join(" -> ")
end

edits = [{"op" => "disconnect", "index" => 2}]
fixed = Graaf.edit(source, edits, schema: "Dag")
checked = Graaf.parse(fixed, schema: "Dag")
puts Graaf.prove(checked, claim, schema: "Dag")["status"]
