# Graph proofs

Run `proofs/check` from the repository root with Lean 4 on the path. With elan, the [toolchain file](lean-toolchain) selects the tested release. The suite uses Lean's own distribution, builds in a temporary directory, treats warnings as errors and [audits theorem dependencies](Audit.lean) against Lean's [standard axioms](https://lean-lang.org/doc/reference/latest/Axioms/). Cargo builds and Graaf documents need no proof tooling.

The [release example](../docs/contracts.md) shows what the result means in a Graaf document.

## What the tests mean

| Claim | Evidence for one instance | General Lean results |
| --- | --- | --- |
| Chaining keeps each kind and payload on its own edge | A start ID and a list of annotations with their targets | [Each arrow pairs with its preceding ID. Expansion preserves the exact list of annotations and targets, its length and any split at a shared endpoint.](Graaf/Chain.lean) |
| Every vertex is reachable | Original edge positions in discovery order | [A tree proves coverage. Every fully reachable graph admits a tree.](Graaf/Reachability.lean) |
| The target is unreachable | A set containing the entry, excluding the target and closed under outgoing edges | [A cut rules out every path. Every missing path admits a cut.](Graaf/Reachability.lean) |
| Every path to a live target crosses a marked edge | A path to the target and a cut after removing the marked edges | [A gate has a certificate. A bypass has a replayable route.](Graaf/Policy.lean) |
| Every cycle uses a marked edge | A rank per vertex that falls along every unmarked edge | [Such ranks exist exactly when there is no unmarked cycle. A budget on marked traversals limits the length of one walk.](Graaf/Rank.lean) |
| A fact holds on every arrival at a live target | One positive trace and a set of possible states closed under all transitions | [Either the requirement holds or a trace reaches the target without the fact, provided the target is live.](Graaf/Contracts.lean) |
| Both ends of every relationship are allowed | The resolved node kinds and the rule for each edge | [The Boolean endpoint check accepts exactly the compatible links, individually and together.](Graaf/Relations.lean) |
| Structural edges leave execution unchanged | A list of relationships and the actual alternatives for each executable edge | [Filtering out relations preserves the ordered event list, all arrivals and the decision about a required result.](Graaf/Relations.lean) |
| The latest result matches on every arrival | A producer ID and a required result | [Tracking one Boolean agrees with tracking the latest result.](Graaf/Outcomes.lean) |
| The decision procedure distinguishes success, a failing arrival and an unreachable target | A finite list of transitions | [The search covers every reachable state and returns exactly the right verdict.](Graaf/Decision.lean) |

Soundness means accepted evidence implies the claim. Completeness means evidence exists when the claim holds, subject to the hypotheses in the theorem. A rejected witness can just be a bad witness. Use a separate counterexample to disprove a claim.

[Graph examples](Checks.lean) include parallel edges, a wrong root, malformed evidence and a retry. [Contract examples](ContractTests.lean) distinguish an edge label from a fact. The same edge may carry both successful and failed outcomes in a host that allows a step to continue after failure. The fact starts absent. An outcome can establish, preserve or clear it. A disconnected target cannot satisfy the requirement.

## Structural queries

[Analysis](Graaf/Analysis.lean) gives an independent specification of simple paths. Removing loops preserves reachability, introduces no new visits and cannot increase distance. Enumeration includes exactly the vertex-simple traces within the requested edge limit. On a valid finite graph this suffices to find a shortest path and decide which checkpoints occur on every path. The live-target check is separate. The model also proves that removing arrivals at a checkpoint finds bypasses, that mutual reachability is an equivalence relation, and that a positive-length cycle contradicts a forward topological order.

[AnalysisCases](AnalysisCases.lean) enumerates all 512 directed graphs on three vertices, including self-loops. Each of the nine ordered vertex pairs gets four digits for shortest distance (9 for unreachable), number of simple paths, membership in the same component and a mask of mandatory checkpoints. A final bit records cycles. The [Rust suite](../tests/analysis.rs) compares those answers, replays cycle witnesses and separately tests parallel links, filters and deep inputs. This checks the algorithms against a small exhaustive model. It does not certify the Rust queue, stack, traversal order or memory layout.

## Checking Rust against Lean

[DecisionCases.lean](DecisionCases.lean) enumerates all subsets of the eight possible labelled edges between two vertices, including self-loops and parallel results. It tries both choices of entry, producer, target and required result. That gives 256 graphs × 16 requirements. The Lean model computes 256 satisfied cases (`+`), 3,328 violations (`-`) and 512 unreachable targets (`?`).

`proofs/check` regenerates the [answer table](decisions.txt) in a temporary directory and compares every cell. Each row is an edge set and each column is a requirement. The bit order is documented in the generator. `cargo test --test requirements --locked` reads that same table, constructs typed Rust graphs through the public API and replays all failing routes. The two suites run separately so Rust users do not need Lean installed.

[RelationCases.lean](RelationCases.lean) generates [two more rows](relations.txt). The first checks four relationship rules against the nine endpoint pairs of `Directory`, `File` and `Symbol`. The second covers 625 two-node graphs. Each of four directed pairs can be absent, a `pass`, a `reject`, an unknown-result route or a structural link. Entry and producer are vertex 0, the target is vertex 1 and the required result is `pass`. The answers are satisfied (`+`), violated (`-`) and unreachable (`?`). Run `cargo test --test edge_kinds --test execution --locked` to compare real documents with both rows. The proof script regenerates and checks the rows independently.

The chain proof starts after parsing. The annotation type can hold any payload and metadata. The [Rust chain test](../tests/execution.rs) compares 64 three-arrow chains with separate statements and checks each formatted document.

The projection theorem fixes the host’s assignment of results to transitions. It allows self-loops and parallel connections. It makes no claim that a host callback will assign the same results if presented with a different input graph. Deleting a structural relationship can still change topology, including ordinary reachability.

To review a deliberate change, compare the generated output with the table and review the proofs, the examples and the Rust implementation together. An agreement at these sizes does not prove equivalence for all Rust inputs.

## Scope

Vertices are dense indices. A graph may contain self-loops and parallel edges. A mark is chosen for one claim at a time. For a route policy it identifies an edge of interest. For a path limit it identifies transitions that spend one unit of a shared, nonrenewable budget. The path limit counts transitions in a single walk. It says nothing about total work across branches or whether an external action finishes.

The Lean checkers are executable mathematical models. The Rust [proof tests](../tests/proofs.rs) exercise the production traversal and verifier. The Lean model checks all endpoints, while the Rust witness verifier checks selected edges and relies on checked construction for the rest. The parser, ID resolution, Rust implementations and the host's translation of outcomes into transitions remain outside these proofs.

When adding a graph rule, give it a precise proposition, prove the checker sound in Lean, and test the Rust API on real documents. State the completeness conditions and test damaged evidence. Keep proof syntax out of Graaf documents.

## Conjunctions

[Conjunction.lean](Graaf/Conjunction.lean) proves that a nonempty list of requirements holds on every history arriving at a live target exactly when every single-fact decision holds. [ConjunctionCases.lean](ConjunctionCases.lean) enumerates 256 three-vertex edge sets and four pairs of required outcomes. The Rust suite reads the resulting 1,024 decisions.

## Edge identity

[Identity.lean](Graaf/Identity.lean) proves that a sequential seen-key check accepts exactly the lists with distinct projected keys. Host equality and hashing must agree on keys. The projection includes the ordered endpoints.

## Multigraph comparison

[Difference.lean](Graaf/Difference.lean) treats each endpoint pair and schema key independently. Removing common occurrences leaves disjoint payloads with the correct counts. Matching the rest as updates preserves multiplicity. There are no additions, updates or removals exactly when the two lists are permutations. Relative order is a separate change. The [Rust tests](../tests/diff.rs) compare all 961 pairs of binary lists of length zero through four against [DifferenceCases.lean](DifferenceCases.lean). This model assumes correct keys and does not formalize serialization or the hash table.
