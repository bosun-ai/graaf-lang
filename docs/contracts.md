# Require a result on every route

The [release example](../examples/release/release.graaf) has three routes. Publishing needs a passing review, even if a future edit adds a way around the check.

```graaf
Release {
    entry: review
    publish: Run("ship") requires review.pass with { label: "Publish" }
    review: Check
    build: Run("build")
    explain: Run("explain")

    review -> build -> publish
    review -fail-> explain
}
```

The [schema](../examples/release/schema.rs) gives `Check` and `Run` two possible results, `pass` and `fail`. Here `pass` is the default. The first arrow out of review can be written `review -pass-> build`. An outcome arrow adds a route. A requirement checks every arrival without adding, removing or scheduling a route.

Run both examples from the repository root. The second command adds `explain -> build` and exits with an error. Neither command executes the strings in the document.

```sh
cargo run --example release
cargo run --example release -- --bypass
```

```text
bypass.graaf: steps[0].needs: publish requires review.pass
  review -fail-> explain -> build -> publish
```

The path uses the field's Serde name, `needs`. The primary span selects `review.pass`. The spans in `error.route()` trace the failure back through the source. For an edited Rust value, `Checked::new(&graph)` returns a `Violation` with the original edge indices.

## What counts as a pass?

Before the first review there is no result. Each completed review replaces its previous result. A failed retry therefore clears an earlier pass. Results from other steps do not change what the review established.

For `publish` to satisfy the requirement, it must be reachable and the latest review must have passed on **every** arrival. Reaching it before any review fails this rule. A disconnected target fails as well. A path that never reaches publish imposes no extra obligation. The requirement makes no claim that a real run will eventually publish.

The host owns the meaning of each result. A domain can use the same syntax for `payment.authorized` or `scan.clean`. A successful command can establish an exit status. Business approval or a statement about a particular artifact revision needs a host that actually tracks it. Enforce mandatory policy in the host, since an author can remove an optional clause.

## Routing and results

An `EdgeKind` variant has one role. All three participate in graph traversal, reachability, cycle checks and duplicate checks. Only the last two participate in execution.

| Variant annotation | Role | Effect when leaving the producer |
| --- | --- | --- |
| None | Relation | No transition. A dependency or reference cannot create an execution path. |
| `#[graaf(route)]` | Route | Allows a transition. The result is unknown unless the host supplies it. |
| `#[graaf(outcome)]` | Outcome | Allows a transition and records the named result by default. |

For instance, `review -fail-> explain` followed by `explain -references-> publish` does not let a failed review reach publication in the execution model. Replacing the reference with an execution route does. A node reachable only through references still fails a requirement because it has no execution arrival. A label such as `loop_limit` can select a route without being a result anyone can require.

Some hosts let several results take the same edge. In Bosun, a failure with `continue_on_error` and no remaining failure handler can take the success route. Claiming success in that situation would let a failed review reach a protected step. Use `#[graaf(outcomes = task_outcomes)]` to supply all actual results in edge order. The [derive guide](schema.md#outcome-rules) explains the callback.

Return one result set per stored edge, using `AnyOf(&[])` for each structural relationship. The checker rejects attempts to enable those edges. Include every possible execution transition. Extra transitions can cause conservative rejections. An omitted transition can make an unsafe graph appear safe. Reject cases that the host cannot represent faithfully, such as a parallel join without a rule for combining results.

## How the check works

For each distinct `node.port`, the checker starts at the entry with the fact absent. It visits at most two states per node, one where the fact holds and one where it does not. A breadth-first walk retains the first predecessor of each state. A bad arrival gives a shortest counterexample for that requirement in the host model. An entry that violates its own requirement has a zero-edge counterexample. No search data remains in the checked graph.

[Creusot contracts](https://guide.creusot.rs/pearlite.html) motivate stating an obligation at its point of use. [Logical views](https://guide.creusot.rs/view.html) separate graph semantics from storage. Graaf uses Lean 4 for the proofs and keeps proof syntax out of documents.

- [Relations](../proofs/Graaf/Relations.lean) proves that removing structural edges preserves execution arrivals and the requirement verdict for fixed transition results.
- [Outcomes](../proofs/Graaf/Outcomes.lean) proves that a single Boolean fact preserves exactly the information needed about the latest named result.
- [Contracts](../proofs/Graaf/Contracts.lean) proves when witnesses and failing traces establish a claim.
- [Conjunction](queries.md) explains how to require several results and enforce an independent policy.
- [Decision](../proofs/Graaf/Decision.lean) proves a terminating reference procedure distinguishes a satisfied requirement, a counterexample and an unreachable target.
- [Rust tests](../tests/requirements.rs) compare the production search with [Lean-generated answers](../proofs/DecisionCases.lean) on all two-node graphs with two named results. They also replay the reported routes.

The proofs apply to the model. The Rust implementation, parser and application-specific translation into outcomes remain trusted code. See [the proof guide](../proofs/README.md) for precise limits.
