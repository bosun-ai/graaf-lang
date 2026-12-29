import Std

/-!
# Can we reach every vertex from the root?

A small piece of evidence can answer a question about arbitrarily long paths.
For a **yes**, give a tree as a list of edge positions. Each edge discovers
one new vertex. For a **no**, name a missing vertex and give a cut, a list of
vertices that contains the root and has no edge leading out.

Try `Checks.lean`. With edges `[1 → 2, 0 → 1]` and root `0`, the tree is
`[1, 0]`. Position 1 reaches vertex 1, then position 0 reaches vertex 2.
In `[0 → 1, 2 → 1]`, the cut `[0, 1]` rules out any path from 0 to 2.

Start with `cut_sound` and its helper `stays_inside`. The tree proof uses the
same idea of preserving a fact at every step. The two completeness proofs
then ask whether the right evidence always exists.
-/

namespace Graaf

/-- One directed edge after the host has resolved node IDs to numbers. -/
structure Edge where
  /-- Vertex the edge leaves. -/
  src : Nat
  /-- Vertex the edge enters. -/
  dst : Nat
  /-- A flag chosen for a particular policy or cost calculation. -/
  marked : Bool
  deriving DecidableEq, Repr

/-- A finite directed graph. A loop or repeated edge is a valid entry in `edges`. -/
structure Graph where
  /-- Number of vertices, including isolated ones. -/
  size : Nat
  /-- Edges in input order. Positions in this list identify individual occurrences. -/
  edges : List Edge
  deriving Repr

/--
Check that each edge joins two vertices in the graph.
The caller checks the root and any target separately.
-/
def Graph.valid (g : Graph) : Bool :=
  g.edges.all fun e => decide (e.src < g.size ∧ e.dst < g.size)

/-- Extract the two index limits for a particular edge from the whole-graph check. -/
theorem Graph.endpoints {g : Graph} (ok : g.valid) {e : Edge} (he : e ∈ g.edges) :
    e.src < g.size ∧ e.dst < g.size :=
  of_decide_eq_true (List.all_eq_true.mp ok e he)

/--
`Reach g root v` says that a finite directed walk leads from `root` to `v`.
Marks play no part here. The rules alone put no range check on `root`.
-/
inductive Reach (g : Graph) (root : Nat) : Nat → Prop
  /-- Stay at the root without following any edges. -/
  | start : Reach g root root
  /-- Extend a path to the source by one edge from this graph. -/
  | step {e : Edge} : Reach g root e.src → e ∈ g.edges → Reach g root e.dst

/-- Every vertex with index less than `g.size` has a path from the root. -/
def AllReachable (g : Graph) (root : Nat) : Prop :=
  ∀ v, v < g.size → Reach g root v

/--
A path that starts inside a set closed under outgoing edges stays inside.
The induction follows the construction of the path. `ih` says we are still
inside just before the last edge. `closed` carries that fact across it.
-/
private theorem stays_inside {g : Graph} {root v : Nat} {inside : List Nat}
    (start : root ∈ inside) (closed : ∀ e ∈ g.edges, e.src ∈ inside → e.dst ∈ inside)
    (path : Reach g root v) : v ∈ inside := by
  induction path with
  | start => exact start
  | @step e _ edge ih => exact closed e edge ih

/--
Read edge positions from left to right, starting with the vertices in `seen`.
Reject a missing edge, an unknown source or a repeated destination.
When the list ends, check that `seen` covers the graph.
-/
def replay (g : Graph) : List Nat → List Nat → Bool
  | seen, [] => (List.range g.size).all (fun v => seen.contains v)
  | seen, i :: tail =>
    match g.edges[i]? with
    | none => false
    | some e => if e.src ∈ seen ∧ e.dst ∉ seen then replay g (e.dst :: seen) tail else false

/--
Check a discovery tree rooted at `root`. The root is already known, so a
graph with `n` vertices needs exactly `n - 1` discoveries. A single vertex
needs no edges. An empty graph has no valid root.
-/
def verifyTree (g : Graph) (root : Nat) (tree : List Nat) : Bool :=
  g.valid && decide (root < g.size) && (tree.length + 1 == g.size) && replay g [root] tree

/--
If every vertex in `seen` already has a path, successful replay proves coverage.
The induction consumes the tree while allowing `seen` to grow.
-/
private theorem replay_sound {g : Graph} {root : Nat} {seen tree : List Nat}
    (paths : ∀ v ∈ seen, Reach g root v) (ok : replay g seen tree) :
    AllReachable g root := by
  induction tree generalizing seen with
  | nil =>
    intro v hv
    -- The final coverage check puts any in-range vertex in `seen`.
    exact paths v (List.contains_iff_mem.mp (List.all_eq_true.mp ok v (List.mem_range.mpr hv)))
  | cons i tail ih =>
    rw [replay] at ok
    split at ok
    · contradiction
    next e get =>
      split at ok
      next h =>
        -- The rest of the replay succeeded. To use `ih`, prove the path
        -- invariant for the larger list, splitting off the new destination.
        apply ih _ ok
        intro v hv
        rcases List.mem_cons.mp hv with rfl | old
        · exact Reach.step (paths e.src h.1) (List.mem_of_getElem? get)
        · exact paths v old
      · contradiction

/--
An accepted tree proves every vertex reachable.
To start `replay_sound`, only the root needs a path. Zero steps suffice.
-/
theorem tree_sound {g : Graph} {root : Nat} {tree : List Nat}
    (ok : verifyTree g root tree) : AllReachable g root := by
  apply replay_sound _ (Bool.and_eq_true_iff.mp ok).2
  simp only [List.mem_singleton]
  rintro v rfl
  exact Reach.start

/--
Check that `inside` contains the root, excludes the target and has no edge
leading outside. Edges pointing in are fine. Extra vertices are safe as
long as all these conditions still hold.
-/
def verifyCut (g : Graph) (root target : Nat) (inside : List Nat) : Bool :=
  g.valid && decide (root < g.size ∧ target < g.size ∧ root ∈ inside ∧ target ∉ inside) &&
    g.edges.all (fun e => decide (e.src ∈ inside → e.dst ∈ inside))

/--
An accepted cut proves the target unreachable.
A path to it would put the target inside by `stays_inside`, contradicting
the check that the target is outside.
-/
theorem cut_sound {g : Graph} {root target : Nat} {inside : List Nat}
    (ok : verifyCut g root target inside) : ¬ Reach g root target := by
  -- Unpack the Boolean checks into facts about vertices and edges.
  simp only [verifyCut, Bool.and_eq_true, decide_eq_true_eq, List.all_eq_true] at ok
  obtain ⟨⟨_,_,_,start,excluded⟩,closed⟩ := ok
  exact fun path => excluded (stays_inside start closed path)

/--
On a valid graph with both endpoints in range, every unreachable target
has a cut. Take exactly the reachable vertices. Extending a path by one
edge proves closure. This is an existence argument, with no search order.
-/
theorem cut_complete {g : Graph} {root target : Nat}
    (well : g.valid) (hr : root < g.size) (ht : target < g.size) (no : ¬ Reach g root target) :
    ∃ inside, verifyCut g root target inside = true := by
  classical
  -- `classical` lets us select a set by a proposition, even without an algorithm for it.
  refine ⟨(List.range g.size).filter (fun v => decide (Reach g root v)), ?_⟩
  simp only [verifyCut, Bool.and_eq_true, decide_eq_true_eq, List.all_eq_true,
    List.mem_filter, List.mem_range]
  refine ⟨⟨well,hr,ht,⟨hr,Reach.start⟩,fun h => no h.2⟩, ?_⟩
  exact fun e he src => ⟨(Graph.endpoints well he).2, Reach.step src.2 he⟩

/--
If all vertices are reachable and `seen` contains the root but is too short
to contain every vertex, an edge must lead from `seen` to a fresh vertex.
-/
private theorem frontier {g : Graph} {root : Nat} {seen : List Nat}
    (all : AllReachable g root) (first : root ∈ seen) (short : seen.length < g.size) :
    ∃ e ∈ g.edges, e.src ∈ seen ∧ e.dst ∉ seen := by
  apply Classical.byContradiction
  intro absent
  -- Suppose there were no such edge. Then `seen` would be closed.
  have closed : ∀ e ∈ g.edges, e.src ∈ seen → e.dst ∈ seen := by
    intro e he h
    apply Classical.byContradiction
    intro missing
    exact absent ⟨e,he,h,missing⟩
  -- Every path would stay in `seen`, forcing at least `g.size` entries.
  have full : List.range g.size ⊆ seen := by
    intro v hv
    exact stays_inside first closed (all v (List.mem_range.mp hv))
  have large := List.nodup_range.length_le_of_subset full
  simp only [List.length_range] at large
  omega

/--
Finish a tree in exactly `left` discoveries. The vertices already in `seen`
are distinct, in range and include the root. The equation `count` says each
remaining discovery accounts for one missing vertex.
-/
private theorem extend {g : Graph} {root : Nat} {seen : List Nat}
    (well : g.valid) (all : AllReachable g root) (start : root ∈ seen)
    (unique : seen.Nodup) (inRange : ∀ v ∈ seen, v < g.size)
    (left : Nat) (count : seen.length + left = g.size) :
    ∃ tree, tree.length = left ∧ replay g seen tree = true := by
  induction left generalizing seen with
  | zero =>
    refine ⟨[], rfl, List.all_eq_true.mpr ?_⟩
    intro v hv
    apply List.contains_iff_mem.mpr
    apply Classical.byContradiction
    intro missing
    -- Adding a missing vertex would fit one more distinct vertex than the
    -- graph has. `omega` rules out that arithmetic once we compare lengths.
    have unique' : (v :: seen).Nodup := List.nodup_cons.mpr ⟨missing,unique⟩
    have subset : v :: seen ⊆ List.range g.size := by
      intro u hu
      rcases List.mem_cons.mp hu with rfl | old
      · exact hv
      · exact List.mem_range.mpr (inRange u old)
    have fit := unique'.length_le_of_subset subset
    simp only [List.length_cons, List.length_range] at fit
    omega
  | succ left ih =>
    obtain ⟨e,edge,src,fresh⟩ := frontier all start (by omega)
    -- Record the edge's position so the checker can replay this discovery.
    obtain ⟨i,get⟩ := List.getElem?_of_mem edge
    have inside : ∀ v ∈ e.dst :: seen, v < g.size := by
      intro v hv
      rcases List.mem_cons.mp hv with rfl | old
      · exact (Graph.endpoints well edge).2
      · exact inRange v old
    have next : (e.dst :: seen).length + left = g.size := by
      rw [List.length_cons]
      omega
    -- One fresh vertex trades one unit of `left` for one more entry in `seen`.
    obtain ⟨tail,hlen,ok⟩ := ih (List.mem_cons_of_mem _ start)
      (List.nodup_cons.mpr ⟨fresh,unique⟩) inside next
    exact ⟨i :: tail, by simp [hlen], by simp [replay, get, src, fresh, ok]⟩

/--
On a valid graph with a valid root, full reachability guarantees an accepted
tree. Start with the root alone, then use `extend` for the remaining vertices.
-/
theorem tree_complete {g : Graph} {root : Nat} (well : g.valid) (hr : root < g.size)
    (all : AllReachable g root) : ∃ tree, verifyTree g root tree = true := by
  have only : ∀ v ∈ [root], v < g.size := by simpa using hr
  have count : [root].length + (g.size - 1) = g.size := by
    simp only [List.length_cons, List.length_nil]
    omega
  obtain ⟨tree,len,ok⟩ := extend well all (by simp : root ∈ [root]) (by simp) only _ count
  have size : tree.length + 1 = g.size := by omega
  exact ⟨tree, by simp [verifyTree, well, hr, size, ok]⟩

end Graaf
