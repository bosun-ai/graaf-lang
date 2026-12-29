import Graaf.Rank
import Graaf.Chain

/-!
# Small examples to read alongside the graph proofs

In each triple `⟨source, destination, marked⟩`, the last field selects
an edge for the current question. Edge positions start at zero.

Read the first example from the outside in. Its goal is `AllReachable line 0`.
`tree_sound` reduces this to checking a particular tree. `by decide` runs
the check in Lean. The next examples change one detail at a time to show
what the checker rejects. A rejected tree alone tells us nothing about
whether a different tree would work.
-/

open Graaf

/-- `0 → 1 → 2` with edges stored in reverse travel order. -/
private def line : Graph := ⟨3, [⟨1,2,false⟩, ⟨0,1,false⟩]⟩

/-- `0 → 1 ← 2`. Vertex 1 has no outgoing edge, so 0 cannot reach 2. -/
private def split : Graph := ⟨3, [⟨0,1,false⟩, ⟨2,1,false⟩]⟩

-- Start at 0. Edge 1 discovers 1, then edge 0 discovers 2.
example : AllReachable line 0 := tree_sound (tree := [1,0]) (by decide)
-- Try an unknown source, an already discovered vertex, a missing edge and a wrong root.
example : verifyTree line 0 [0,1] = false := by decide
example : verifyTree line 0 [1,1] = false := by decide
example : verifyTree line 0 [1,4] = false := by decide
example : verifyTree line 1 [1,0] = false := by decide

-- One vertex needs no discoveries. An empty graph has no root.
-- Even an unused edge with an invalid endpoint fails the graph check.
example : verifyTree ⟨1,[]⟩ 0 [] = true := by decide
example : verifyTree ⟨0,[]⟩ 0 [] = false := by decide
example : verifyTree ⟨2,[⟨0,1,false⟩,⟨0,2,false⟩]⟩ 0 [0] = false := by decide

-- Here `[0,1]` lists vertices inside a cut. Try an escaping edge, a cut
-- including the target, a missing root and an out-of-range target.
example : ¬ Reach split 0 2 := cut_sound (inside := [0,1]) (by decide)
example : verifyCut line 0 2 [0,1] = false := by decide
example : verifyCut split 0 2 [0,1,2] = false := by decide
example : verifyCut split 0 2 [] = false := by decide
example : verifyCut split 0 3 [0,1] = false := by decide

/-- The only way from 0 to 2 uses the marked edge from 1 to 2. -/
private def safe : Graph := ⟨3, [⟨0,1,false⟩, ⟨1,2,true⟩]⟩

/-- Edge 2 is an unmarked alternative to edge 1 with the same endpoints. -/
private def bypass : Graph := ⟨3, [⟨0,1,false⟩, ⟨1,2,true⟩, ⟨1,2,false⟩]⟩

-- Reachability still holds with the extra edge. The gate no longer does.
example : AllReachable bypass 0 := tree_sound (tree := [0,1]) (by decide)
example : RequiresMark safe 0 2 := gate_sound (route := [0,1]) (inside := [0,1]) (by decide)
example : ¬ RequiresMark bypass 0 2 := bypass_sound (indices := [0,2]) (by decide)
example : verifyGate bypass 0 2 [0,1] [0,1] = false := by decide
example : verifyGate split 0 2 [0,1] [0,1] = false := by decide
example : verifyBypass bypass 0 2 [0,1] = false := by decide
example : verifyBypass bypass 0 2 [2] = false := by decide
example : verifyBypass bypass 0 2 [0,3] = false := by decide
-- An empty route is a valid bypass when the target is the root.
example : verifyBypass bypass 0 0 [] = true := by decide

/-- One marked retry at 0 and two unmarked exits. Either exit ends the walk. -/
private def retry : Graph := ⟨3,[⟨0,0,true⟩,⟨0,1,false⟩,⟨0,2,false⟩]⟩

/-- Leaving the retry unmarked permits a loop without spending any budget. -/
private def missed : Graph := ⟨3,[⟨0,0,false⟩,⟨0,1,false⟩,⟨0,2,false⟩]⟩

-- The rank must fall on each unmarked step. Check the marks, ranks, height and endpoints.
example : verifyRank retry [1,0,0] 2 = true := by decide
example : verifyRank missed [1,0,0] 2 = false := by decide
example : verifyRank retry [1,0,1] 2 = false := by decide
example : verifyRank retry [1,0] 2 = false := by decide
example : verifyRank retry [1,0,0] 1 = false := by decide
example : verifyRank ⟨2,[⟨3,0,true⟩]⟩ [0,0] 1 = false := by decide
example : verifyRank ⟨2,[⟨0,2,true⟩]⟩ [0,0] 1 = false := by decide
example : verifyRank ⟨0,[]⟩ [] 0 = true := by decide
example : verifyRank ⟨1,[]⟩ [0] 0 = false := by decide

-- The line strictly descends. For the retry graph, two marked loops
-- and one exit give three steps. `path_limit` covers every possible walk.
example : NoFreeCycle line := rank_acyclic (ranks := [2,1,0]) (height := 3) (by decide)
example {v n k : Nat} (w : Walk retry 0 v n k) (budget : k ≤ 2) : n ≤ 3 := by
  exact Nat.le_trans (path_limit (ranks := [1,0,0]) (height := 2) (by decide) w budget)
    (by decide)

-- A return to `a` is still a separate edge. Each arrow keeps its own data
-- whether the annotations are numbers or names.
example : Chain.expand "a" [(0, "b"), (5, "c"), (7, "a")] =
    [("a", 0, "b"), ("b", 5, "c"), ("c", 7, "a")] := by decide
example : Chain.expand "a" [("calls", "b"), ("reads", "c")] =
    [("a", "calls", "b"), ("b", "reads", "c")] := by decide
