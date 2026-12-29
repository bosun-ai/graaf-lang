import { edit, parse, prove, type Claim } from "graaf-lang";

const source = `Dag {
    entry: start
    start: Node
    review: Node
    ship: Node
    start -> review -> ship
    start -> ship
}`;
const options = { schema: "Dag" } as const;
const graph = parse(source, options);
const claim: Claim = { kind: "checkpoint", from: "start", through: "review", to: "ship" };
const verdict = prove(graph, claim, options);
if (verdict.status === "counterexample") {
    console.log(verdict.trace.path.nodes.join(" -> "));
}

const fixed = edit(source, [{ op: "disconnect", index: 2 }], options);
const checked = parse(fixed, options);
console.log(prove(checked, claim, options).status);
