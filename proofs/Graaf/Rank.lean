import Graaf.Policy

/-!
# How long can a walk be if retries cost a unit?

Give every vertex a natural number called its rank. Every unmarked step
must lower the rank by at least one. A marked step can raise the rank
again. `jump` accounts for the step itself and any increase.

In the `retry` graph in `Checks.lean`, vertex 0 has rank 1, each exit has
rank 0 and a marked loop goes from 0 back to 0. The loop costs one mark
and leaves the rank unchanged, so `jump` is 1. With two marks available,
a walk from 0 can take at most three steps. Two loops and an exit attain it.

Read `rank_sound` for the accounting, `path_limit` for the resulting limit
and `rank_complete` for why suitable ranks exist whenever every cycle uses
a mark. The host chooses the marks and supplies any budget.
-/

namespace Graaf

/--
Look up a vertex's rank, using zero for a missing entry. `verifyRank`
checks the list length and endpoints before relying on any edge lookup.
-/
def level (ranks : List Nat) (v : Nat) : Nat := ranks[v]?.getD 0

/--
Require a valid graph and exactly one rank per vertex, each below `height`.
An unmarked edge must strictly decrease rank. A marked edge may go anywhere
in the graph, including back to its own source.
-/
def verifyRank (g : Graph) (ranks : List Nat) (height : Nat) : Bool :=
  g.valid && (g.size == ranks.length) && ranks.all (fun r => decide (r < height)) &&
    g.edges.all (fun e => e.marked || decide (level ranks e.dst < level ranks e.src))

/--
Largest value of `destination rank + 1 - source rank` across the edges.
Subtraction on natural numbers stops at zero, so an edge that drops one
or more levels contributes zero. The empty list also gives zero.
-/
def jump (ranks : List Nat) : List Edge → Nat
  | [] => 0
  | e :: tail => max (level ranks e.dst + 1 - level ranks e.src) (jump ranks tail)

/--
For any edge, its source rank plus `jump` covers the step and the new rank.
Either the edge is first or the maximum over the tail already covers it.
-/
private theorem edge_jump {es : List Edge} {e : Edge} (ranks : List Nat) (he : e ∈ es) :
    level ranks e.dst + 1 ≤ level ranks e.src + jump ranks es := by
  induction es with
  | nil => contradiction
  | cons a tail ih =>
    rw [jump]
    rcases List.mem_cons.mp he with rfl | prior
    · omega
    · have := ih prior
      omega

/--
Steps taken plus rank remaining never exceed the initial rank plus
`jump` for each marked traversal. Keeping the final rank in the formula
makes the induction work when another step follows.
-/
theorem rank_sound {g : Graph} {ranks : List Nat} {height s t n k : Nat}
    (ok : verifyRank g ranks height) (w : Walk g s t n k) :
    n + level ranks t ≤ k * jump ranks g.edges + level ranks s := by
  induction w with
  | start => simp
  | @step e n k _ he ih =>
    have rule := List.all_eq_true.mp (Bool.and_eq_true_iff.mp ok).2 e he
    cases h : e.marked with
    | false =>
      -- The rank falls by at least one, covering this step at no extra cost.
      simp [h] at rule
      simp only [Edge.cost, h, Bool.false_eq_true, ite_false, Nat.add_zero]
      omega
    | true =>
      -- An extra mark adds one `jump`. The edge inequality pays for this step.
      have := edge_jump ranks he
      simp only [Edge.cost, h, ite_true, Nat.succ_mul]
      omega

/--
If the walk spends at most `budget` marks, it takes at most
`budget * jump + starting rank` steps. Drop the nonnegative final rank
from `rank_sound`. This counts one walk, with no claim about parallel
work or how long an individual step takes.
-/
theorem path_limit {g : Graph} {ranks : List Nat} {height s t n k budget : Nat}
    (ok : verifyRank g ranks height) (w : Walk g s t n k) (spent : k ≤ budget) :
    n ≤ budget * jump ranks g.edges + level ranks s := by
  have := rank_sound ok w
  have := Nat.mul_le_mul_right (jump ranks g.edges) spent
  omega

/-- Returning to the start with zero marks is possible only in zero steps. -/
def NoFreeCycle (g : Graph) : Prop := ∀ v n, Walk g v v n 0 → n = 0

/--
Accepted ranks rule out an unmarked cycle. On a closed walk the initial
and final ranks cancel. Without marks there is nothing left to pay for a step.
-/
theorem rank_acyclic {g : Graph} {ranks : List Nat} {height : Nat}
    (ok : verifyRank g ranks height) : NoFreeCycle g := by
  intro v n w
  have h := rank_sound ok w
  simp only [Nat.zero_mul, Nat.zero_add] at h
  omega

/-- Put an edge before an existing path by replaying the path from the new start. -/
private theorem prepend {g : Graph} {e : Edge} {v : Nat}
    (edge : e ∈ g.edges) (path : Reach g e.dst v) : Reach g e.src v := by
  induction path with
  | start => exact Reach.step Reach.start edge
  | step _ next ih => exact Reach.step ih next

/--
Collect in-range vertices reachable from `u` without marks, including `u`
when it is in range. This set is used to prove existence. Computing the
checker only needs the supplied ranks.
-/
private noncomputable def descendants (g : Graph) (u : Nat) : List Nat := by
  classical
  exact (List.range g.size).filter (fun v => decide (Reach (g.allowed true) u v))

/-- Membership means both a valid vertex number and a path using only unmarked edges. -/
private theorem descendant_iff {g : Graph} {u v : Nat} :
    v ∈ descendants g u ↔ v < g.size ∧ Reach (g.allowed true) u v := by
  simp [descendants]

/--
For an unmarked edge `u → v`, every descendant of `v` is also a descendant
of `u`. Vertex `u` belongs only to the larger set, since a return path from
`v` to `u` would close an unmarked cycle. Hence the size strictly decreases.
-/
private theorem shrinks {g : Graph} {e : Edge} (well : g.valid) (dag : NoFreeCycle g)
    (he : e ∈ g.edges) (free : e.marked = false) :
    (descendants g e.dst).length < (descendants g e.src).length := by
  have edge : e ∈ (g.allowed true).edges := List.mem_filter.mpr ⟨he,by simp [free]⟩
  -- First rule out a way back to the source using only unmarked edges.
  have missing : e.src ∉ descendants g e.dst := by
    intro member
    obtain ⟨n,w⟩ := no_marks_iff.mp (descendant_iff.mp member).2
    have cycle : Walk g e.dst e.dst (n+1) 0 := by
      simpa [Edge.cost,free] using Walk.step w he
    exact Nat.succ_ne_zero n (dag _ _ cycle)
  -- Now exhibit one extra member, the source, alongside every downstream vertex.
  have incl : e.src :: descendants g e.dst ⊆ descendants g e.src := by
    intro v hv
    apply descendant_iff.mpr
    rcases List.mem_cons.mp hv with rfl | prev
    · exact ⟨(Graph.endpoints well he).1, Reach.start⟩
    · obtain ⟨valid,path⟩ := descendant_iff.mp prev
      exact ⟨valid, prepend edge path⟩
  -- The filtered range has no repeats, so the extra member increases the count.
  have unique : (e.src :: descendants g e.dst).Nodup :=
    List.nodup_cons.mpr ⟨missing, List.Nodup.sublist List.filter_sublist List.nodup_range⟩
  exact unique.length_le_of_subset incl

/--
Every valid graph with no unmarked cycle admits ranks. Give a vertex one
point per distinct descendant reachable without marks. Each count is at
most the graph size, so `g.size + 1` is a strict upper limit.
-/
theorem rank_complete {g : Graph} (well : g.valid) (dag : NoFreeCycle g) :
    ∃ ranks height, verifyRank g ranks height = true := by
  let ranks := (List.range g.size).map (fun v => (descendants g v).length)
  -- The list is in vertex order. Reading position `v` recovers the count for `v`.
  have lookup : ∀ v, v < g.size → level ranks v = (descendants g v).length := by
    intro v hv
    simp [level, ranks, List.getElem?_range hv]
  refine ⟨ranks,g.size+1, ?_⟩
  simp only [verifyRank, Bool.and_eq_true, beq_iff_eq, List.all_eq_true, decide_eq_true_eq]
  refine ⟨⟨⟨well,by simp [ranks]⟩, ?_⟩, ?_⟩
  · intro r hr
    obtain ⟨v,_,rfl⟩ := List.mem_map.mp hr
    unfold descendants
    exact Nat.lt_succ_of_le (Nat.le_trans (List.length_filter_le _ _) (Nat.le_of_eq List.length_range))
  · intro e he
    obtain ⟨src,dst⟩ := Graph.endpoints well he
    cases mark : e.marked with
    | true => simp
    | false => simpa [lookup e.src src,lookup e.dst dst] using shrinks well dag he mark

end Graaf
