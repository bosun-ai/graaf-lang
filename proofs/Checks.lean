import Graaf.Rank
import Graaf.Chain

open Graaf

-- The certificate holds *edge positions*, in the order that discovers vertices.
private def line : Graph := ⟨3, [⟨1,2,false⟩, ⟨0,1,false⟩]⟩
private def split : Graph := ⟨3, [⟨0,1,false⟩, ⟨2,1,false⟩]⟩

example : AllReachable line 0 := tree_sound (tree := [1,0]) (by decide)
example : verifyTree line 0 [0,1] = false := by decide
example : verifyTree line 0 [1,1] = false := by decide
example : verifyTree line 0 [1,4] = false := by decide
example : verifyTree line 1 [1,0] = false := by decide
example : verifyTree ⟨1,[]⟩ 0 [] = true := by decide
example : verifyTree ⟨0,[]⟩ 0 [] = false := by decide
example : verifyTree ⟨2,[⟨0,1,false⟩,⟨0,2,false⟩]⟩ 0 [0] = false := by decide
example : ¬ Reach split 0 2 := cut_sound (inside := [0,1]) (by decide)
example : verifyCut line 0 2 [0,1] = false := by decide
example : verifyCut split 0 2 [0,1,2] = false := by decide
example : verifyCut split 0 2 [] = false := by decide
example : verifyCut split 0 3 [0,1] = false := by decide

-- Only one edge is marked. The parallel edge bypasses it.
private def safe : Graph := ⟨3, [⟨0,1,false⟩, ⟨1,2,true⟩]⟩
private def bypass : Graph := ⟨3, [⟨0,1,false⟩, ⟨1,2,true⟩, ⟨1,2,false⟩]⟩

example : AllReachable bypass 0 := tree_sound (tree := [0,1]) (by decide)
example : RequiresMark safe 0 2 := gate_sound (route := [0,1]) (inside := [0,1]) (by decide)
example : ¬ RequiresMark bypass 0 2 := bypass_sound (indices := [0,2]) (by decide)
example : verifyGate bypass 0 2 [0,1] [0,1] = false := by decide
example : verifyGate split 0 2 [0,1] [0,1] = false := by decide
example : verifyBypass bypass 0 2 [0,1] = false := by decide
example : verifyBypass bypass 0 2 [2] = false := by decide
example : verifyBypass bypass 0 2 [0,3] = false := by decide
example : verifyBypass bypass 0 0 [] = true := by decide

-- The first edge returns to the same step. It must consume budget.
private def retry : Graph := ⟨3,[⟨0,0,true⟩,⟨0,1,false⟩,⟨0,2,false⟩]⟩
private def missed : Graph := ⟨3,[⟨0,0,false⟩,⟨0,1,false⟩,⟨0,2,false⟩]⟩

example : verifyRank retry [1,0,0] 2 = true := by decide
example : verifyRank missed [1,0,0] 2 = false := by decide
example : verifyRank retry [1,0,1] 2 = false := by decide
example : verifyRank retry [1,0] 2 = false := by decide
example : verifyRank retry [1,0,0] 1 = false := by decide
example : verifyRank ⟨2,[⟨3,0,true⟩]⟩ [0,0] 1 = false := by decide
example : verifyRank ⟨2,[⟨0,2,true⟩]⟩ [0,0] 1 = false := by decide
example : verifyRank ⟨0,[]⟩ [] 0 = true := by decide
example : verifyRank ⟨1,[]⟩ [0] 0 = false := by decide
example : NoFreeCycle line := rank_acyclic (ranks := [2,1,0]) (height := 3) (by decide)
example {v n k : Nat} (w : Walk retry 0 v n k) (budget : k ≤ 2) : n ≤ 3 := by
  exact Nat.le_trans (path_limit (ranks := [1,0,0]) (height := 2) (by decide) w budget)
    (by decide)

-- A chain keeps every label with its own destination, including on a return.
example : Chain.expand "a" [(0, "b"), (5, "c"), (7, "a")] =
    [("a", 0, "b"), ("b", 5, "c"), ("c", 7, "a")] := by decide
example : Chain.expand "a" [("calls", "b"), ("reads", "c")] =
    [("a", "calls", "b"), ("b", "reads", "c")] := by decide
