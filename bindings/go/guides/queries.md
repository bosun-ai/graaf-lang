# Ask a question the author cannot remove

A store needs an authorization and a reservation before it ships. A document can declare both facts. The store can also keep its own mandatory policy outside the document.

```graaf
Order {
    entry: payment
    payment: Authorize
    stock: Reserve
    ship: Ship requires [payment.authorized, stock.reserved]

    payment -authorized-> stock -reserved-> ship
    payment -documents-> ship
}
```

The [Rust schema](../examples/fulfillment/schema.rs) has one field annotated with `#[graaf(requires)]`. Its type is `Option<Requirements>`. A single fact such as `requires stock.reserved` still serializes as a string. Multiple facts serialize as a nonempty array. A one-element list writes back as a scalar. The older type `Option<Requirement>` accepts only scalars.

All required results must hold on **every individual arrival**. Taking a connection from a producer replaces its previous result, including after a retry. The clause creates no synchronization. Results from separate branches cannot be combined. In this example the direct `documents` relationship contributes to topology and carries no execution.

## Run it

```sh
cargo run --features proofs --example fulfillment
```

The [example](../examples/fulfillment/main.rs) removes the inline clause and changes the direct link to an actual authorization route. The caller still catches `payment -authorized-> ship` with no reservation.

```rust,ignore
use graaf::{Analyze, Claim, Requirement, Verdict};

let reserved = Requirement::new("stock", "reserved")?;
let claim = Claim::Arrival { at: "ship", requires: &reserved };
let decision = graph.analysis().prove(claim)?;
let allow = matches!(decision, Verdict::Proven(_));
```

Enable `proofs` for these queries. This includes `analysis`. Reading documents with inline requirements needs neither optional feature.

| Claim | Successful evidence | Failure |
| --- | --- | --- |
| `Reachable { from, to }` | A shortest path, possibly empty | Unreachable |
| `Checkpoint { from, through, to }` | A live path and the reachable set after deleting the checkpoint | A path avoiding the checkpoint, or unreachable |
| `Acyclic` | A topological order for the full selection | A directed cycle |
| `Arrival { at, requires }` | A live trace and both possible truth values at every node | An offending trace, unreachable, or unsupported |

Structural queries follow the view's selection, including structural links by default. Checkpoints include the endpoints. Arrival queries always start at the declared entry and require the complete view. On a filtered view, a graph with no entry or a host that declines to describe its behavior, they return `Verdict::Unsupported` with a reason. Invalid IDs, invalid fact names and malformed host tables are errors. Only `Proven` should satisfy a mandatory policy.

A trace gives the original node and edge positions, including repeated visits and parallel edges. For arrivals it also gives the actual result for each hop. A route label can differ from this result. `None` means an unknown result. A failed requirement at entry has zero hops. Use `trace.path.edge_spans::<G>(&spans)` with the source map of the same revision. Never reuse positions across edits.

Each search takes linear graph space and time for a fixed vocabulary and a fixed maximum number of results per edge, plus the host's modeling cost. Inline clauses share one search per distinct fact. Each independent query returns its own evidence.

The [Lean model](../proofs/Graaf/Conjunction.lean) connects actual event histories to each producer's latest result and proves the conjunction decision in both directions. [Rust tests](../tests/conjunctions.rs) compare it with 1,024 decisions including retries and disconnected targets. The [single-fact tests](../tests/requirements.rs) compare 4,096 cases and replay counterexamples. These claims assume the host supplied every possible sequential transition. They establish neither runtime success nor termination.
