import Graaf.Reachability

namespace Graaf

def Edge.cost (e : Edge) : Nat := if e.marked then 1 else 0

/-- Count both transitions and marked transitions, including repeated uses of one edge. -/
inductive Walk (g : Graph) (root : Nat) : Nat → Nat → Nat → Prop
  | start : Walk g root root 0 0
  | step {e : Edge} {n k : Nat} :
      Walk g root e.src n k → e ∈ g.edges → Walk g root e.dst (n+1) (k+e.cost)

/-- Only the truth of the mark matters. Two parallel edges need not agree. -/
def Graph.allowed (g : Graph) (block : Bool) : Graph :=
  ⟨g.size, g.edges.filter (fun e => !(block && e.marked))⟩

@[simp] theorem Graph.allowed_all (g : Graph) : g.allowed false = g := by
  have keep : g.edges.filter (fun e => !(false && e.marked)) = g.edges :=
    List.filter_eq_self.mpr (by simp)
  simp only [allowed, keep]

theorem Graph.allowed_valid {g : Graph} (ok : g.valid) (block : Bool) :
    (g.allowed block).valid := by
  apply List.all_eq_true.mpr
  intro e he
  exact List.all_eq_true.mp ok e (List.mem_filter.mp he).1

theorem no_marks_iff {g : Graph} {s t : Nat} :
    Reach (g.allowed true) s t ↔ ∃ n, Walk g s t n 0 := by
  constructor
  · intro path
    induction path with
    | start => exact ⟨0, Walk.start⟩
    | @step e _ h ih =>
      obtain ⟨n,w⟩ := ih
      obtain ⟨edge,plain⟩ := List.mem_filter.mp h
      have zero : e.cost = 0 := by simp [Edge.cost, show e.marked = false by simpa using plain]
      exact ⟨n+1, by simpa [zero] using Walk.step w edge⟩
  · rintro ⟨n,w⟩
    generalize h : 0 = k at w
    induction w with
    | start => exact Reach.start
    | @step e n k _ edge ih =>
      have eq : k = 0 ∧ e.cost = 0 := by omega
      have plain : e.marked = false := by simpa [Edge.cost] using eq.2
      exact Reach.step (ih eq.1.symm) (List.mem_filter.mpr ⟨edge, by simp [plain]⟩)

/-- Replay original edge positions. Never renumber them after filtering. -/
def follow (g : Graph) (block : Bool) : Nat → List Nat → Option Nat
  | v, [] => some v
  | v, i :: tail =>
    match g.edges[i]? with
    | none => none
    | some e => if e.src = v ∧ !(block && e.marked) then follow g block e.dst tail else none

private theorem follow_sound {g : Graph} {s t : Nat} {block : Bool} {ids : List Nat}
    (ok : follow g block s ids = some t) : Reach (g.allowed block) s t := by
  suffices ∀ v, Reach (g.allowed block) s v → follow g block v ids = some t →
      Reach (g.allowed block) s t from this s Reach.start ok
  clear ok
  induction ids with
  | nil =>
    intro v path result
    simp only [follow, Option.some.injEq] at result
    exact result ▸ path
  | cons i tail ih =>
    intro v path success
    rw [follow] at success
    split at success
    · contradiction
    next e get =>
      split at success
      next h =>
        obtain ⟨rfl,allowed⟩ := h
        exact ih e.dst (Reach.step path (List.mem_filter.mpr ⟨List.mem_of_getElem? get,allowed⟩)) success
      · contradiction

private theorem follow_append {g : Graph} {block : Bool} {s v : Nat} {ids : List Nat}
    (ok : follow g block s ids = some v) (tail : List Nat) :
    follow g block s (ids ++ tail) = follow g block v tail := by
  induction ids generalizing s with
  | nil =>
    simp [follow] at ok
    simp [ok]
  | cons i ids ih =>
    rw [follow] at ok
    rw [List.cons_append, follow]
    split at ok
    · contradiction
    next e get =>
      split at ok
      next h => simpa [get, h] using ih ok
      · contradiction

private theorem follow_complete {g : Graph} {s t : Nat} {block : Bool}
    (path : Reach (g.allowed block) s t) : ∃ ids, follow g block s ids = some t := by
  induction path with
  | start => exact ⟨[], rfl⟩
  | @step e _ h ih =>
    obtain ⟨edge,allow⟩ := List.mem_filter.mp h
    obtain ⟨i,get⟩ := List.getElem?_of_mem edge
    obtain ⟨ids,ok⟩ := ih
    refine ⟨ids ++ [i], ?_⟩
    rw [follow_append ok]
    simp [follow, get, allow]

/-- A real path exists, and every such walk uses a marked edge. -/
def RequiresMark (g : Graph) (root target : Nat) : Prop :=
  Reach g root target ∧ ∀ n k, Walk g root target n k → 0 < k

def verifyGate (g : Graph) (root target : Nat) (route inside : List Nat) : Bool :=
  g.valid && (follow g false root route == some target) &&
    verifyCut (g.allowed true) root target inside

def verifyBypass (g : Graph) (root target : Nat) (indices : List Nat) : Bool :=
  g.valid && decide (root < g.size ∧ target < g.size) &&
    (follow g true root indices == some target)

theorem gate_sound {g : Graph} {root target : Nat} {route inside : List Nat}
    (ok : verifyGate g root target route inside) : RequiresMark g root target := by
  simp only [verifyGate, Bool.and_eq_true, beq_iff_eq] at ok
  refine ⟨by simpa using follow_sound ok.1.2, ?_⟩
  intro n k w
  cases k with
  | zero => exact False.elim (cut_sound ok.2 (no_marks_iff.mpr ⟨n,w⟩))
  | succ => exact Nat.succ_pos _

theorem gate_complete {g : Graph} {root target : Nat}
    (well : g.valid) (hr : root < g.size) (ht : target < g.size)
    (gate : RequiresMark g root target) :
    ∃ route inside, verifyGate g root target route inside = true := by
  have no : ¬ Reach (g.allowed true) root target := by
    intro path
    obtain ⟨n,w⟩ := no_marks_iff.mp path
    exact Nat.lt_irrefl _ (gate.2 n 0 w)
  obtain ⟨route,ok⟩ := follow_complete (show Reach (g.allowed false) root target by simpa using gate.1)
  obtain ⟨inside,cut⟩ := cut_complete (Graph.allowed_valid well true) hr ht no
  exact ⟨route,inside, by simp [verifyGate, well, ok, cut]⟩

theorem bypass_sound {g : Graph} {root target : Nat} {indices : List Nat}
    (ok : verifyBypass g root target indices) : ¬ RequiresMark g root target := by
  simp only [verifyBypass, Bool.and_eq_true, beq_iff_eq] at ok
  obtain ⟨n,w⟩ := no_marks_iff.mp (follow_sound ok.2)
  exact fun gate => Nat.lt_irrefl _ (gate.2 n 0 w)

theorem bypass_complete {g : Graph} {root target : Nat}
    (well : g.valid) (hr : root < g.size) (ht : target < g.size)
    (path : Reach g root target) (bad : ¬ RequiresMark g root target) :
    ∃ ids, verifyBypass g root target ids = true := by
  have free : Reach (g.allowed true) root target := by
    apply Classical.byContradiction
    intro no
    apply bad
    refine ⟨path, ?_⟩
    intro n k w
    cases k with
    | zero => exact False.elim (no (no_marks_iff.mpr ⟨n,w⟩))
    | succ => exact Nat.succ_pos _
  obtain ⟨ids,ok⟩ := follow_complete free
  exact ⟨ids, by simp [verifyBypass, well, hr, ht, ok]⟩

end Graaf
