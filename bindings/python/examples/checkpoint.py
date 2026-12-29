import graaf_lang as graaf

source = """Dag {
    entry: start
    start: Node
    review: Node
    ship: Node
    start -> review -> ship
    start -> ship
}"""
graph = graaf.loads(source, schema="Dag")
claim: graaf.Claim = {
    "kind": "checkpoint", "from": "start", "through": "review", "to": "ship"
}
verdict = graaf.prove(graph, claim, schema="Dag")
if verdict["status"] == "counterexample":
    print(" -> ".join(verdict["trace"]["path"]["nodes"]))

edits: list[graaf.Edit] = [{"op": "disconnect", "index": 2}]
fixed = graaf.edit(source, edits, schema="Dag")
checked = graaf.loads(fixed, schema="Dag")
print(graaf.prove(checked, claim, schema="Dag")["status"])
