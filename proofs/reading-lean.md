# Read one Lean proof

**Can vertex 0 reach vertex 2?** Start with this graph from
[Checks.lean](Checks.lean). The arrows matter.

```text
0 → 1 ← 2
```

Starting at 0 we can visit 1. The edge from 2 points into 1, so we cannot
follow it to 2. Draw a circle around 0 and 1. The walk starts in the
circle and no arrow leads out. That is the whole argument.

[Reachability.lean](Graaf/Reachability.lean) calls the list of vertices
in the circle `inside`. A list that contains the root, excludes the target
and has no outgoing edge to the outside gives a **cut**. It works even
when there are loops inside the circle.

## Try changing the graph

With the [pinned Lean version](lean-toolchain), run this from the repository
root. It feeds the proof file and a few extra commands to Lean without
editing the file. You can also paste the Lean lines from `open Graaf` through
the last `#eval` at the end of a scratch copy of `Graaf/Reachability.lean`.

```sh
cd proofs
cat Graaf/Reachability.lean - <<'LEAN' | lean --stdin
open Graaf
def line : Graph := ⟨3, [⟨1,2,false⟩, ⟨0,1,false⟩]⟩
def split : Graph := ⟨3, [⟨0,1,false⟩, ⟨2,1,false⟩]⟩
#eval verifyTree line 0 [1,0]   -- true
#eval verifyTree line 0 [0,1]   -- false
#eval verifyCut split 0 2 [0,1]  -- true
#eval verifyCut line 0 2 [0,1]  -- false
LEAN
```

In each graph the 3 is the vertex count. Each triple describes a source,
a destination and a mark. Reachability ignores the marks. A tree lists
edge positions. A cut lists vertex numbers. For `line`, the edge `1 → 2`
leaves the circle, so the same cut fails.

## From a check to a theorem

Here is how [Checks.lean](Checks.lean) uses that successful cut to prove a claim.

```lean
example : ¬ Reach split 0 2 := cut_sound (inside := [0,1]) (by decide)
```

Read `¬ Reach split 0 2` as “there is no path from 0 to 2 in `split`”.
The example gives `cut_sound` the list `[0,1]` and a proof that the checker
accepts it. Lean infers the graph, root and target from the claim. The
expression `by decide` works here because all the checks on this finite
list can be evaluated.

The interesting question is why a successful check rules out **every**
finite path. Here is the full theorem from [Reachability.lean](Graaf/Reachability.lean).

```lean
theorem cut_sound {g : Graph} {root target : Nat} {inside : List Nat}
    (ok : verifyCut g root target inside) : ¬ Reach g root target := by
  -- Unpack the Boolean checks into facts about vertices and edges.
  simp only [verifyCut, Bool.and_eq_true, decide_eq_true_eq, List.all_eq_true] at ok
  obtain ⟨⟨_,_,_,start,excluded⟩,closed⟩ := ok
  exact fun path => excluded (stays_inside start closed path)
```

### First read the signature

* The braces mark arguments Lean can often infer. `g` is any graph,
  `root` and `target` are natural numbers, and `inside` is a list of them.
* `(ok : verifyCut g root target inside)` supplies the assumption that the
  Boolean checker returned true. The name `ok` lets the proof use it.
* The claim after the last colon is `¬ Reach g root target`. Everything
  after `:= by` explains why it follows.

### Then follow the three proof steps

**1. Open up the check.** `simp only [...] at ok` unfolds `verifyCut` and
uses the listed rules to turn Boolean tests into facts. In particular,
`List.all_eq_true` changes a successful scan of the edges into a statement
we can use for any one of those edges.

**2. Name the useful facts.** `obtain` unpacks the nested “and” statements.
The three underscores skip graph validity and the two index checks. This
part of the argument needs just three facts.

| Name | In any graph | In our example |
| --- | --- | --- |
| `start` | The root belongs to `inside`. | 0 is in `[0,1]`. |
| `excluded` | The target lies outside. | 2 is absent from `[0,1]`. |
| `closed` | Each edge starting inside ends inside. | The only edge leaving 0 or 1 goes from 0 to 1. |

**3. Rule out the path.** In Lean a proof of `¬ P` can be a function
that takes a proof of `P` and derives a contradiction. Read the last line
from the inside out.

1. `fun path =>` supposes we have a path to the target.
2. `stays_inside start closed path` shows the target belongs to `inside`.
3. `excluded` says this is impossible. `exact` supplies that whole argument
   as the proof.

## What did `stays_inside` do?

It proves a slightly more useful claim. **Every path from the root ends
inside**, whichever vertex it reaches. A path is constructed in one of
two ways, and `induction path` gives one case for each.

```lean
  induction path with
  | start => exact start
  | @step e _ edge ih => exact closed e edge ih
```

* In the `start` case we took zero steps. The endpoint is the root, so
  the assumption named `start` gives membership directly.
* In the `step` case, imagine covering the last arrow `e` with your hand.
  The induction hypothesis `ih` says that the shorter path ended inside,
  at the source of `e`. The proof `edge` says `e` belongs to this graph.
  Apply `closed` to those facts and the destination is inside too.

The `@` in the pattern exposes the edge that Lean would otherwise infer.
The underscore skips the proof of the shorter path because `ih` already
tells us what we need about it. This is why the proof covers paths of any
finite length, including ones that revisit a vertex.

For the other direction, look at `cut_complete`. Given a valid graph and
endpoints in range, it **assumes** there is no path and **chooses** all
reachable vertices as `inside`. That set contains
the root, excludes the target and is closed because following one more
edge gives another path. This proves a suitable cut exists. To see how an
actual finite search can find all reachable states, follow `growth` and
`within_exact` in [Decision.lean](Graaf/Decision.lean).

## A key for the other files

| When you see | Read it as |
| --- | --- |
| `def`, `theorem`, `example` | Define something, prove a named statement, or check a statement without naming it. |
| `inductive`, `.start`, `.step` | An inductive definition lists the ways to construct a value or proof. For `Reach`, either start at the root or extend an existing path. |
| `Prop`, `Bool`, `decide` | A claim we can prove, a true/false value, and a way to compute a value for a decidable claim. |
| `∀ v`, `∃ v`, `∈`, `∉` | For every `v`, there exists a `v`, belongs to, does not belong to. |
| `A ∧ B`, `A ∨ B`, `A → B` | Both, either, or a way to get `B` from `A`. |
| `h : A ↔ B` | An equivalence. `h.mp` goes from `A` to `B` and `h.mpr` goes back. |
| `⟨a,b⟩`, `h.1`, `h.2` | Supply a pair of values or proofs, then select the first or second part. For an existence claim, give a witness and its proof. |
| `x :: xs`, `xs ++ ys`, `xs.Nodup` | Put one item at the front, join two lists, or say that a list has no repeats. |
| `Nat`, `n + 1`, `n - m` | A natural number (including zero), its successor, or subtraction that stops at zero. |
| `have h := …`, `let x := …` | Name an intermediate result or a local value. |
| `intro`, `rintro`, `rcases` | Name an assumption, introduce and unpack it, or split existing evidence into cases. |
| `rw [h]`, `rw [← h]`, `rfl` | Rewrite using an equality or equivalence, rewrite in reverse, or close an equality whose sides compute to the same thing. |
| `simp`, `simpa using h` | Simplify the goal using known rules, or use `h` after simplifying both it and the goal. |
| `apply`, `refine ⟨x, ?_⟩` | Use a result and prove its remaining assumptions, or give the witness `x` and leave its proof as the next goal. |
| `cases`, `split`, `·` | Consider constructors, follow branches of a conditional or match, or focus on a single remaining goal. |
| `induction xs generalizing seen` | Prove the result for smaller `xs` while allowing `seen` to change, as it does during replay. |
| `t₁ <;> t₂` | Run the first tactic, then run the second on each goal it leaves. |
| `omega`, `grind` | Let Lean finish arithmetic on natural numbers or integers, or combine known facts to settle a goal. |
| `classical`, `noncomputable` | A proof may reason by cases without providing a decision algorithm. A definition marked `noncomputable` need not produce executable code. |

For a tactic you encounter elsewhere, see the [Lean tactic reference](https://lean-lang.org/doc/reference/latest/Tactic-Proofs/Tactic-Reference/).
Return to the [map of Graaf's proofs](README.md#choose-a-question) to choose the next question.
