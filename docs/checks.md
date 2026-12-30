# Guarantees and cost

## What a successful read means

A Graaf value is a finite directed multigraph. Its vertices are the positions in the host's ordered node slice. Every vertex has a unique string ID. Each edge has one resolved source and one resolved target. A graph may contain self-loops, parallel edges, isolated nodes or disconnected components unless the host rules exclude them. IDs used in text must also fit the identifier grammar.

A read has three stages.

1. Parse the text into its Serde data shape. Reject malformed syntax, conflicting declarations and unknown node or edge kinds.
2. Deserialize the host type. This is where range checks, data types, defaults and custom deserializers apply.
3. Construct `Checked<G>`. Resolve the IDs, apply the schema's edge rules, build ordered adjacency and enforce the requested topology.

A read returns the checked value or a diagnostic. Callers do not receive a partially resolved graph. `Checked::new` starts at stage three for callers that already own typed data. `to_string` is a formatter. If the input value came from an unchecked source, construct `Checked<G>` before treating its topology as valid.

The wrapper exposes a shared borrow. Calling `into_inner()` consumes it and discards the adjacency index. Rebuild the wrapper after editing. Manual trait implementations must return consistent slices, IDs, entry and endpoints for the lifetime of a shared borrow. Interior mutation of graph identity would break that contract.

## Reachability

For entry vertex s, the claim is that every vertex v has a directed path from s to v. The empty path reaches s. The checker starts with s marked and follows every outgoing edge from a newly visited vertex.

**Soundness.** Only s is marked initially. Each later mark is reached by appending an existing edge to a path to its already marked parent. Induction on discovery order gives a real path for every mark.

**Completeness.** On termination the marked set is closed under outgoing edges. Any path from s to an unmarked vertex would have a first edge leaving that set. Its source was processed and would have marked the target, a contradiction. Each vertex is scheduled at most once, so the algorithm terminates on finite graphs.

For a separate witness, call `checked.reachability_from(root_position)`. It returns exactly V − 1 original edge positions in discovery order. To verify the claim, supply the root position independently to `proof.verify(graph, root_position)`. The verifier reads only host data. It starts with the requested ID, then requires each cited edge to leave a reached ID and add a fresh ID. Finally it removes every declared node ID from the reached set, rejecting duplicates or missing vertices. The length and freshness checks exclude extra IDs. The proof certifies the requested root and graph as supplied to the verifier. It does not check unrelated edges or execute a host policy.

The verifier rejects an unknown root, missing or repeated tree edges, an out-of-range edge index and an order that relies on an undiscovered parent. Distinct valid trees may prove the same claim. A caller comparing an old witness against changed data must provide the intended root and the current data explicitly.

## Other properties

- **Acyclicity** uses an iterative depth-first search of every component. An edge to an active ancestor closes a directed cycle. In a cycle the first discovered vertex cannot finish before every reachable vertex on that cycle has been explored, so some edge returns to an active vertex.
- **Unique edges** uses a set of ordered pairs. Different payloads and edge kinds cannot distinguish two edges under this rule. Use a host rule for domain constraints and omit this option when parallel edges carry meaning.
- **Endpoint kinds** are checked on each resolved edge. Each nonempty list must contain the actual node kind on that side. [Lean proves both directions](../proofs/Graaf/Relations.lean) for individual links and lists of links. A host can supply an additional Rust rule over the two nodes and the edge payload. That function remains the host’s responsibility.

These checks are structural. A workflow with conditions may have routes that never fire. Runtime availability, permissions, termination and data-dependent joins require their own contracts.

## Every arrival has a required result

Structural relationships count for every check above. They never supply execution transitions. For fixed host results, [removing structural relationships](../proofs/Graaf/Relations.lean) preserves the execution traces and the verdict of each requirement. A target reachable only over structural relationships fails the execution check.

[Requirements](contracts.md) add a separate check on the transitions supplied by the host. A transition includes both an edge and one possible result of its source. For each distinct reference, keep the current vertex and one Boolean that records whether the producer's latest result matches. The initial state is the entry with that flag clear. A transition out of the producer sets the flag according to the actual result. Any other transition preserves it.

A target satisfies the requirement exactly when it can be reached with the flag set and cannot be reached with the flag clear. [Lean proves](../proofs/Graaf/Outcomes.lean) this agrees with tracking the full result. A predecessor per reached state lets the checker reconstruct a failing route without retaining complete paths. The Rust search uses a queue. The [Lean reference procedure](../proofs/Graaf/Decision.lean) independently expands a set of states to closure.

## Memory and performance

For a Rust graph, the derived schema describes the edge kinds, allowed endpoints and roles. The host edge owns its enum and any payload. A larger enum can increase the size of the host’s edge array.

For a project schema, the graph borrows the compiled schema once. An arrow stores its source ID, target ID, kind name and payload. The [heap comparison](benchmarks.md#sharing-endpoint-rules) measures the savings. Both readers keep the same two integers per edge in the adjacency index.

Graaf resolves the two IDs and checks uniqueness before calling `GraphSchema::check_endpoints` for the allowed pair. A derived graph uses its enum declarations and default kind. A project graph looks up the pair in the compiled schema. Any host `check_edge` rule runs last, with the original edge position.

Checked construction uses a temporary map from borrowed IDs to dense 32-bit positions and a temporary vector of resolved pairs. Counting outgoing edges and filling the destination slices backwards preserves the original order of each source's transitions. The maps and temporary pairs are dropped after construction.

| Retained data | Bytes |
| --- | ---: |
| Offset array | 4 × (V + 1) |
| Outgoing records, each with a target and an original edge position | 8 × E |
| Optional reachability tree, when explicitly requested | 4 × (V − 1) |

`index_bytes()` measures the first two buffers. It excludes the host graph, pointer headers, allocator overhead, source text, locations and temporary storage. A chain of 10,000 vertices and 9,999 edges needs 119,996 bytes for its index. The host still owns its typed data, including string IDs and any string-valued edge endpoints. The implementation rejects node or edge counts that exceed 32-bit positions.

With expected constant-time hash operations, topology construction and traversal cost O(V + E) plus the cost of hashing IDs and running host rules. A single outgoing lookup costs O(1) plus the degree of the source to iterate. Edge and node order are stable within the document. The optional petgraph conversion allocates its own graph structure and borrows the payloads.

With R uses of D distinct requirements, the checker groups references in O(R log(D + 1)) comparisons. It scans at most two states per node and visits each enabled outcome at most twice per distinct requirement. For T outcomes over E edges, the searches cost O(D × (V + E + T)), plus host mapping and vocabulary lookup. The searches share results for repeated uses and run one at a time. Temporary storage is O(V + E + R) for the built-in representation. No predecessor or outcome table survives construction. When there are no requirements, the host outcome callback and the searches are skipped.

The parser retains two vectors of node and edge records during the syntax pass. IDs are slices into the source. Kinds and named ports refer to the schema. The Serde reader supplies fields one record at a time, so a plain transition needs no temporary dictionary. The parser stores each `requires` reference as a single string. A node only allocates a metadata map for nonempty `with` fields. A host that uses `String` takes its own copies of IDs. A host that [borrows identifiers](schema.md#borrowing-identifiers) keeps the input alive instead. The parser still materializes payloads and metadata as JSON-compatible values. Some host representations, including flattened Serde fields, can allocate additional temporary storage.

Peak memory includes these temporary records and can exceed the retained size significantly. A normal successful read skips location strings. For a type or topology error, the syntax pass is repeated to locate the failure without rerunning host code. The editor API records a map eagerly. Applications processing untrusted documents should set input-size and resource limits appropriate to their use case.

The [Criterion benchmarks](benchmarks.md) compare the handwritten reader with a Pest implementation and measure the heap in a separate process.

## Reproduce the checks

```sh
cargo test --test proofs --test requirements --locked
proofs/check
cargo run --release --example measure --locked -- 10000 10
```

The [proof tests](../tests/proofs.rs) compare the production traversal with independent transitive closure for every directed graph on one, two or three vertices, including self-loops. They cover 1,570 graph-and-root combinations, damage witnesses and check a 50,000-vertex chain. This is exhaustive at those sizes. The [Lean proofs](../proofs/README.md) establish soundness and completeness of the mathematical witness checkers for arbitrary finite graphs. The Rust tests exercise the implementation independently. Equivalence between Rust and Lean remains unproved.

The [requirement tests](../tests/requirements.rs) compare 4,096 combinations of two-node graphs and requirements with the proved decision procedure. They replay every reported failure against the original edge list. See [the comparison method](../proofs/README.md#checking-rust-against-lean).

The [measurement program](../examples/measure.rs) generates one chain and performs a warm-up before reporting mean time for three separate operations. The two parse measurements include typed decoding, reachability, cycle checks and dropping each result. The traversal follows the chain using an already checked graph. Timings depend on the machine, build and graph shape. Use representative documents and memory profiling before setting a performance target.
