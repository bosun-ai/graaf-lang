import graaf_lang as graaf

source = """Dag {
    entry: start
    start: Node
    review: Node
    ship: Node
    start -> review -> ship
    start -> ship
}"""
doc = graaf.Document.parse("release.graaf", source, schema="Dag")
claim: graaf.Claim = {
    "kind": "checkpoint", "from": "start", "through": "review", "to": "ship"
}
verdict = doc.checked().analysis().prove(claim)
if verdict["status"] == "counterexample":
    start, stop = verdict["trace"]["path"].edge_spans(doc)[0]
    print(doc.source().encode()[start:stop].decode())

edit = doc.edit()
edit.disconnect(doc.edge(2))
fixed = edit.apply()
print(fixed.checked().analysis().prove(claim)["status"])
