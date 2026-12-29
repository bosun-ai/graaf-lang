import { Document, type Claim } from "@bosun-ai/graaf-lang";

const source = `Dag {
    entry: start
    start: Node
    review: Node
    ship: Node
    start -> review -> ship
    start -> ship
}`;
const doc = Document.parse("release.graaf", source, { schema: "Dag" });
const claim: Claim = { kind: "checkpoint", from: "start", through: "review", to: "ship" };
const verdict = doc.checked().analysis().prove(claim);
if (verdict.status === "counterexample") {
    console.log(verdict.trace.path.nodes.join(" -> "));
}

const edit = doc.edit();
edit.disconnect(doc.edge(2));
const fixed = edit.apply();
console.log(fixed.checked().analysis().prove(claim).status);
