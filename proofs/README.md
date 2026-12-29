# Reading Graaf's graph proofs

If a checker says every vertex is reachable, why should you believe it?
Start with the first example in [Checks.lean](Checks.lean). It gives Lean a
graph with three vertices and two numbers as evidence.

```lean
example : AllReachable line 0 := tree_sound (tree := [1,0]) (by decide)
```

The graph is `0 → 1 → 2`, with the edges stored in reverse order.
The numbers in `[1, 0]` are **edge positions**, starting at zero.
Here is what [`verifyTree`](Graaf/Reachability.lean) checks.

| Step | Edge at that position | Vertices reached |
| --- | --- | --- |
| Start at the root | | 0 |
| Read position 1 | 0 → 1 | 0, 1 |
| Read position 0 | 1 → 2 | 0, 1, 2 |

`by decide` checks this particular tree. `tree_sound` supplies the general
argument. The root has a path of length zero. Each discovery extends a
path we already have by one real edge. When the checker reports that all
vertices have been discovered, every one has a path.

Try `[0, 1]` instead. The first edge leaves vertex 1 before we know how to
reach it. The checker rejects that evidence. The graph itself is still
fully reachable.

**[Walk through a proof line by line](reading-lean.md)** to see how Lean
proves a target unreachable, try both graphs and look up unfamiliar notation.
You can read the entire guide without installing Lean.

## Choose a question

Each file opens with a small example or the question it answers. Start with
the named theorem, read what comes before `:= by`, then follow the helpers
used in its proof. A *witness* or *certificate* is the data we give a checker
for one instance, like the two positions above.

| Question | Where to start | What to look for |
| --- | --- | --- |
| What does `a -calls-> b -reads-> c` mean? | [Chain](Graaf/Chain.lean) | `neighbors` determines the sources. `recover` preserves each annotation and target. `split` keeps the same ordered edges. |
| Can the root reach every vertex? | [Reachability](Graaf/Reachability.lean) | `tree_sound` checks a discovery tree. `cut_sound` uses a set no edge can leave to rule out a path. |
| Must a path cross a marked edge? | [Policy](Graaf/Policy.lean) | `gate_sound` combines a real route with a cut after removing marks. `bypass_sound` uses one route that avoids them. |
| How many steps can a walk take? | [Rank](Graaf/Rank.lean) | `path_limit` uses a rank per vertex and a budget for marked traversals. `rank_complete` explains when ranks exist. |
| Is a checkpoint unavoidable? | [Analysis](Graaf/Analysis.lean) | `prune` removes loops. `checkpoint` transfers the answer from simple paths to all walks. |
| Can a file reference authorize a run? | [Relations](Graaf/Relations.lean) | `all_iff` checks endpoint kinds. `projection` shows why removing structural links preserves the execution events. |
| Does a fact hold on every arrival? | [Contracts](Graaf/Contracts.lean) | `requires_sound` checks a good trace and a closed set of states. `violation_sound` checks one bad trace. |
| What if a later review fails? | [Outcomes](Graaf/Outcomes.lean) | `requires_iff_latest` shows that one bit can answer a question about the latest result. |
| Can the search miss an arrival after a loop? | [Decision](Graaf/Decision.lean) | `within_exact` proves the search covers every reachable state. `holds_iff`, `violation_iff` and `unreachable_iff` explain its answers. |
| Can we check several facts independently? | [Conjunction](Graaf/Conjunction.lean) | `requires_all_iff` keeps every fact tied to every history. `decide_all_iff` justifies running the checks separately. |
| Which edges count as duplicates? | [Identity](Graaf/Identity.lean) | `from_empty` characterizes distinct keys. `same_key_iff` explains how ordered endpoints contribute. |
| What happens to repeated payloads in a diff? | [Difference](Graaf/Difference.lean) | `residual_count` counts unmatched copies. `unchanged_payloads_iff` explains why order is a separate change. |

## What the tests mean

**Soundness** goes from accepted evidence to a true claim. **Completeness**
goes from a true claim to the existence of evidence the checker will accept,
under the theorem's assumptions. For example, `tree_complete` assumes valid
endpoints, a root in range and a path to every vertex. It promises a working
discovery order. It leaves the choice of search algorithm open.

A counterexample has its own check. In [Checks.lean](Checks.lean), `safe`
has just one way to get from 1 to 2, a marked edge. `bypass` adds an
unmarked edge beside it. The vertex sequence looks identical either way.
The **position** of the edge in the replay tells us which one the route took.

### From `requires review.pass` to a verdict

In the [release example](../docs/contracts.md), `publish` requires the
latest review to have passed on every arrival. Follow the `review` example
in [ContractTests.lean](ContractTests.lean) with vertex 0 as review and
vertex 3 as publish.

1. The host supplies every possible move and its result. A structural
   connection contributes no move. A route with an unknown result still
   contributes a move.
2. Start at `(0, false)` because no review has run. The event `0 → 1`
   with result `pass` sets the bit to true. The event `1 → 3` with result
   `done` leaves it true because another vertex produced that result.
3. Add a shortcut `2 → 1` after the failed review `0 → 2`. Now the run
   `0 → 2 → 1 → 3` reaches publish with the bit false. The original good
   run still exists.

Watch the search in [Decision.lean](Graaf/Decision.lean) with that
shortcut in place. Each round keeps all earlier states. The table shows
only the new ones.

| Round | New states | What happened |
| --- | --- | --- |
| 0 | `(0, false)` | Start before the first review. |
| 1 | `(1, true)`, `(2, false)` | The review can pass or fail. |
| 2 | `(3, true)`, `(1, false)` | The good run reaches publish. The shortcut carries the failure to 1. Returning to 0 adds nothing new. |
| 3 | `(3, false)` | The failed review reaches publish too. |
| 4 | None | Another step can only reach states we already know. |

Stopping at the first successful arrival in round 2 would give the wrong
answer. The decision uses both possible states at the target.

| Arrivals found at publish | Verdict | Reason |
| --- | --- | --- |
| Only true | `.holds` | Publish is reachable and the latest review always passed. |
| False, with or without true | `.violation` | One failing run is enough. |
| Neither | `.unreachable` | There is no arrival on which to establish the requirement. |

This explains why `violation_complete` needs a reachable target. A
disconnected target also fails the requirement, but no failing route to
it exists. The same issue arises in `bypass_complete`.

### Conjunctions

Suppose shipping requires both authorization and a passing review. One
successful history for each fact could give two different histories.
Graaf asks whether **every** history reaching shipping satisfies **every**
fact. We can check one fact at a time because each check covers all those
histories. The list has a first fact so that even the separate checks must
establish reachability.

## Structural queries

A trace records visits in reverse order, so `0 → 1 → 2` is `[2, 1, 0]`.
Removing a loop keeps the endpoints, adds no visits and cannot increase
length. On a valid finite graph with a valid start, simple paths therefore
suffice for reachability, shortest distance and mandatory checkpoints.

There is one catch. “Every path visits this checkpoint” is true of an
empty collection of paths. The [structural queries](../docs/analysis.md)
also require a reachable target for dominance. The model separately shows
how to find a bypass by removing incoming edges to a checkpoint, provided
the start differs from the checkpoint. It also proves that mutual
reachability defines components and that a positive-length cycle rules
out a forward topological order.

## Edge identity

A host can group edges by ordered endpoints alone or refine the group with
a key, such as a call site. The duplicate check remembers keys already seen.
An edge from `a` to `b` and one from `b` to `a` have different endpoints
when `a` and `b` differ. The host is responsible for stable keys and for
equality and hashing that agree.

## Multigraph comparison

Within one group, equal payloads cancel one occurrence at a time.
Comparing `[A, A, B]` with `[A, C]` leaves `[A, B]` and `[C]`. Pair one
update and count one removal. All change counts are zero exactly when
the lists are permutations. The [Rust comparison](../docs/differences.md)
reports changes in relative order separately.

## Checking Rust against Lean

From the repository root, run the proof suite with the version in
[lean-toolchain](lean-toolchain) on your path. With elan, the toolchain
file selects the version when [the script](check) enters this directory.
The second command runs the corresponding Rust tests independently.

```sh
proofs/check
cargo test -p graaf-lang --locked --all-features \
  --test proofs --test requirements --test conjunctions --test edge_kinds \
  --test execution --test analysis --test diff
```

`proofs/check` builds the modules in a temporary directory, treats warnings
as errors and checks the examples. [Audit.lean](Audit.lean) checks public
theorem explanations and follows theorem dependencies back to Lean's
[standard axioms](https://lean-lang.org/doc/reference/latest/Axioms/).
Its count includes theorems generated by Lean.

The last step regenerates five answer tables and compares them with the
checked-in files. Rust reads those same files, so building and testing Graaf
with Cargo needs no Lean installation.

| Generator and answers | Cases | Rust consumer |
| --- | --- | --- |
| [DecisionCases](DecisionCases.lean) · [decisions.txt](decisions.txt) | 256 two-vertex event sets × 16 requirements. The table contains 256 successes, 3,328 violations and 512 unreachable targets. | [requirements](../tests/requirements.rs) also replays each failing route. |
| [ConjunctionCases](ConjunctionCases.lean) · [conjunctions.txt](conjunctions.txt) | 256 three-vertex event sets × 4 pairs of required outcomes. | [conjunctions](../tests/conjunctions.rs) |
| [RelationCases](RelationCases.lean) · [relations.txt](relations.txt) | Row one checks 4 rules × 9 endpoint pairs. Row two checks 625 graphs with five choices per directed pair. | [edge_kinds](../tests/edge_kinds.rs) and [execution](../tests/execution.rs) |
| [AnalysisCases](AnalysisCases.lean) · [analysis.txt](analysis.txt) | All 512 three-vertex graphs with at most one edge per ordered pair, including loops. Each row covers 9 pairs and a cycle flag. | [analysis](../tests/analysis.rs) also checks cycles, parallel edges, filters and deep inputs. |
| [DifferenceCases](DifferenceCases.lean) · [differences.txt](differences.txt) | All 961 pairs of binary lists of length zero through four. | [diff](../tests/diff.rs) |

To follow one cell, count from zero in `decisions.txt`. Row 4 has only bit
2 set, a pass from 0 to 1. Column 2 asks whether producer 0 passed on every
arrival at 1 from entry 0. Its answer is `+`. Column 3 requires a failure
and gets `-`. The generator explains how to decode any row and column.

Two tests exercise the implementation without a generated table.
[proofs.rs](../tests/proofs.rs) compares reachability with independent
transitive closure, corrupts evidence and checks a long chain.
[execution.rs](../tests/execution.rs) checks 64 three-arrow chains against
separate statements and checks their formatted output.

## Scope

**Lean proves the statements about these models.** The Rust comparisons
exercise concrete inputs. Agreement on those inputs gives regression tests.
Equivalence of the Rust algorithms and Lean models remains unproved.

* The chain model starts after parsing. The topology uses dense vertex
  indices and allows loops and parallel edges. The Lean tree checker
  checks all endpoints. Rust relies on checked construction for edges
  outside the supplied tree.
* A mark has a meaning for one question at a time. For a path limit the
  host must charge every marked traversal against a shared budget that
  cannot be replenished. The limit covers one walk. It says nothing about
  total work across branches or how long external actions take.
* The execution model assumes the host supplies all possible sequential
  results. Filtering structural edges preserves execution for a fixed
  assignment of results to connections. A host that recomputes those
  results from a changed graph could give different answers.
* Parsing, ID resolution, storage layout, serialization and the host's
  choice of keys and results remain outside the proofs.

When extending a rule, state its assumptions and claim in plain language,
then write the proposition and prove the checker sound. Document any
conditions needed for completeness. Include good and damaged evidence and
exercise real documents in Rust. If a table changes, review the changed
answers alongside the proof, generator and Rust implementation.
