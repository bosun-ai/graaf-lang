import Graaf.Reachability

/-!
# Does every route to a reachable target cross a marked edge?

Imagine marking just one of two parallel edges from 1 to 2. A route through
the other edge bypasses the mark, even though it visits the same vertices.
`Checks.lean` calls these examples `safe` and `bypass`.

To prove a gate, show a route to the target, remove the marked edges and
show a cut separating the target from the root. The route matters because
a disconnected target would also pass the cut check. To disprove a gate
at a reachable target, give one route that avoids every mark.

`no_marks_iff` connects these arguments. It lets us switch between deleting
edges and counting how many times a walk uses them. `Rank.lean` uses the
same count to reason about repeated visits.
-/

namespace Graaf

/-- A traversal spends one unit exactly when this edge is marked. -/
def Edge.cost (e : Edge) : Nat := if e.marked then 1 else 0

/--
`Walk g root v n k` records `n` traversals ending at `v`, of which `k` are
marked. Taking the same marked edge twice contributes two to both counts.
-/
inductive Walk (g : Graph) (root : Nat) : Nat → Nat → Nat → Prop
  /-- At the root both counters start at zero. -/
  | start : Walk g root root 0 0
  /-- Add one traversal and charge the cost of the edge just taken. -/
  | step {e : Edge} {n k : Nat} :
      Walk g root e.src n k → e ∈ g.edges → Walk g root e.dst (n+1) (k+e.cost)

/--
Keep the original vertices. With `block` set to `true`, remove all marked
edges. With `false`, leave the graph intact.
-/
def Graph.allowed (g : Graph) (block : Bool) : Graph :=
  ⟨g.size, g.edges.filter (fun e => !(block && e.marked))⟩

/-- Simplify a proof about unrestricted travel to a proof about the original graph. -/
@[simp] theorem Graph.allowed_all (g : Graph) : g.allowed false = g := by
  have keep : g.edges.filter (fun e => !(false && e.marked)) = g.edges :=
    List.filter_eq_self.mpr (by simp)
  simp only [allowed, keep]

/-- Filtering edges preserves endpoint validity because it only removes entries. -/
theorem Graph.allowed_valid {g : Graph} (ok : g.valid) (block : Bool) :
    (g.allowed block).valid := by
  apply List.all_eq_true.mpr
  intro e he
  exact List.all_eq_true.mp ok e (List.mem_filter.mp he).1

/--
A path survives removal of marked edges exactly when the original graph
has a walk of some length with a mark count of zero.
-/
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
    -- Give the zero count a name. The induction then retains the equation `0 = k`.
    generalize h : 0 = k at w
    induction w with
    | start => exact Reach.start
    | @step e n k _ edge ih =>
      -- Counts are natural numbers. A zero sum forces both parts to be zero.
      have eq : k = 0 ∧ e.cost = 0 := by omega
      have plain : e.marked = false := by simpa [Edge.cost] using eq.2
      exact Reach.step (ih eq.1.symm) (List.mem_filter.mpr ⟨edge, by simp [plain]⟩)

/--
Follow a continuous route using positions in the original edge list, even
when blocking marks. Return `none` for an invalid position, a wrong source
or a blocked edge. An empty route stays at the starting vertex.
-/
def follow (g : Graph) (block : Bool) : Nat → List Nat → Option Nat
  | v, [] => some v
  | v, i :: tail =>
    match g.edges[i]? with
    | none => none
    | some e => if e.src = v ∧ !(block && e.marked) then follow g block e.dst tail else none

/-- If replay ends at `t`, the permitted edges give a path to `t`. -/
private theorem follow_sound {g : Graph} {s t : Nat} {block : Bool} {ids : List Nat}
    (ok : follow g block s ids = some t) : Reach (g.allowed block) s t := by
  -- The current vertex changes during replay. Carry a path from the
  -- original start to that vertex as we consume the remaining positions.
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

/-- Once a prefix succeeds, replay its suffix from the vertex the prefix reached. -/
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

/--
Turn a path in the filtered graph into a replayable route. For each step,
look up an occurrence in the original edge list and append its position.
-/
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

/--
The target is reachable and every walk there crosses at least one mark.
If the target is the root, the empty walk already avoids all marks.
-/
def RequiresMark (g : Graph) (root target : Nat) : Prop :=
  Reach g root target ∧ ∀ n k, Walk g root target n k → 0 < k

/--
Check evidence in two graphs. Replay `route` in the full graph, then check
`inside` as a cut in the graph with marked edges removed.
-/
def verifyGate (g : Graph) (root target : Nat) (route inside : List Nat) : Bool :=
  g.valid && (follow g false root route == some target) &&
    verifyCut (g.allowed true) root target inside

/-- Check that `indices` lead from root to target without using a marked edge. -/
def verifyBypass (g : Graph) (root target : Nat) (indices : List Nat) : Bool :=
  g.valid && decide (root < g.size ∧ target < g.size) &&
    (follow g true root indices == some target)

/-- A successful replay proves reachability. The cut rules out a walk with zero marks. -/
theorem gate_sound {g : Graph} {root target : Nat} {route inside : List Nat}
    (ok : verifyGate g root target route inside) : RequiresMark g root target := by
  simp only [verifyGate, Bool.and_eq_true, beq_iff_eq] at ok
  refine ⟨by simpa using follow_sound ok.1.2, ?_⟩
  intro n k w
  cases k with
  | zero => exact False.elim (cut_sound ok.2 (no_marks_iff.mpr ⟨n,w⟩))
  | succ => exact Nat.succ_pos _

/--
For valid endpoints in a valid graph, a true gate has both pieces of
evidence. Use `follow_complete` for the route and `cut_complete` for the cut.
-/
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

/-- One replayed route with zero marks contradicts the claim about every walk. -/
theorem bypass_sound {g : Graph} {root target : Nat} {indices : List Nat}
    (ok : verifyBypass g root target indices) : ¬ RequiresMark g root target := by
  simp only [verifyBypass, Bool.and_eq_true, beq_iff_eq] at ok
  obtain ⟨n,w⟩ := no_marks_iff.mp (follow_sound ok.2)
  exact fun gate => Nat.lt_irrefl _ (gate.2 n 0 w)

/--
On a valid graph with valid endpoints, a failed gate at a reachable target
has a replayable bypass. Without `path`, the failure could mean that the
target is unreachable, in which case there is no route to give.
-/
theorem bypass_complete {g : Graph} {root target : Nat}
    (well : g.valid) (hr : root < g.size) (ht : target < g.size)
    (path : Reach g root target) (bad : ¬ RequiresMark g root target) :
    ∃ ids, verifyBypass g root target ids = true := by
  -- If blocking marks cut every path, `path` and that cut would give a gate.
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
