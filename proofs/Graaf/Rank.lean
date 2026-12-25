import Graaf.Policy

namespace Graaf

def level (ranks : List Nat) (v : Nat) : Nat := ranks[v]?.getD 0

/-- All endpoints must exist, even on marked edges. -/
def verifyRank (g : Graph) (ranks : List Nat) (height : Nat) : Bool :=
  g.valid && (g.size == ranks.length) && ranks.all (fun r => decide (r < height)) &&
    g.edges.all (fun e => e.marked || decide (level ranks e.dst < level ranks e.src))

/-- The extra transitions a single marked edge can buy, including the edge itself. -/
def jump (ranks : List Nat) : List Edge → Nat
  | [] => 0
  | e :: tail => max (level ranks e.dst + 1 - level ranks e.src) (jump ranks tail)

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

theorem rank_sound {g : Graph} {ranks : List Nat} {height s t n k : Nat}
    (ok : verifyRank g ranks height) (w : Walk g s t n k) :
    n + level ranks t ≤ k * jump ranks g.edges + level ranks s := by
  induction w with
  | start => simp
  | @step e n k _ he ih =>
    have rule := List.all_eq_true.mp (Bool.and_eq_true_iff.mp ok).2 e he
    cases h : e.marked with
    | false =>
      simp [h] at rule
      simp only [Edge.cost, h, Bool.false_eq_true, ite_false, Nat.add_zero]
      omega
    | true =>
      have := edge_jump ranks he
      simp only [Edge.cost, h, ite_true, Nat.succ_mul]
      omega

/-- This counts transitions along one walk. It says nothing about parallel work. -/
theorem path_limit {g : Graph} {ranks : List Nat} {height s t n k budget : Nat}
    (ok : verifyRank g ranks height) (w : Walk g s t n k) (spent : k ≤ budget) :
    n ≤ budget * jump ranks g.edges + level ranks s := by
  have := rank_sound ok w
  have := Nat.mul_le_mul_right (jump ranks g.edges) spent
  omega

/-- No positive-length walk can return to its start without using a mark. -/
def NoFreeCycle (g : Graph) : Prop := ∀ v n, Walk g v v n 0 → n = 0

theorem rank_acyclic {g : Graph} {ranks : List Nat} {height : Nat}
    (ok : verifyRank g ranks height) : NoFreeCycle g := by
  intro v n w
  have h := rank_sound ok w
  simp only [Nat.zero_mul, Nat.zero_add] at h
  omega

private theorem prepend {g : Graph} {e : Edge} {v : Nat}
    (edge : e ∈ g.edges) (path : Reach g e.dst v) : Reach g e.src v := by
  induction path with
  | start => exact Reach.step Reach.start edge
  | step _ next ih => exact Reach.step ih next

/-- An abstract choice of ranks for the existence proof, never used by the checker. -/
private noncomputable def descendants (g : Graph) (u : Nat) : List Nat := by
  classical
  exact (List.range g.size).filter (fun v => decide (Reach (g.allowed true) u v))

private theorem descendant_iff {g : Graph} {u v : Nat} :
    v ∈ descendants g u ↔ v < g.size ∧ Reach (g.allowed true) u v := by
  simp [descendants]

private theorem shrinks {g : Graph} {e : Edge} (well : g.valid) (dag : NoFreeCycle g)
    (he : e ∈ g.edges) (free : e.marked = false) :
    (descendants g e.dst).length < (descendants g e.src).length := by
  have edge : e ∈ (g.allowed true).edges := List.mem_filter.mpr ⟨he,by simp [free]⟩
  have missing : e.src ∉ descendants g e.dst := by
    intro member
    obtain ⟨n,w⟩ := no_marks_iff.mp (descendant_iff.mp member).2
    have cycle : Walk g e.dst e.dst (n+1) 0 := by
      simpa [Edge.cost,free] using Walk.step w he
    exact Nat.succ_ne_zero n (dag _ _ cycle)
  have incl : e.src :: descendants g e.dst ⊆ descendants g e.src := by
    intro v hv
    apply descendant_iff.mpr
    rcases List.mem_cons.mp hv with rfl | prev
    · exact ⟨(Graph.endpoints well he).1, Reach.start⟩
    · obtain ⟨valid,path⟩ := descendant_iff.mp prev
      exact ⟨valid, prepend edge path⟩
  have unique : (e.src :: descendants g e.dst).Nodup :=
    List.nodup_cons.mpr ⟨missing, List.Nodup.sublist List.filter_sublist List.nodup_range⟩
  exact unique.length_le_of_subset incl

theorem rank_complete {g : Graph} (well : g.valid) (dag : NoFreeCycle g) :
    ∃ ranks height, verifyRank g ranks height = true := by
  let ranks := (List.range g.size).map (fun v => (descendants g v).length)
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
