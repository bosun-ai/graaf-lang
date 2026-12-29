import Graaf.Rank

/-!
# What can we learn by looking only at simple paths?

A walk may go around a loop any number of times. For reachability, shortest
distance and unavoidable vertices, we can remove loops. For example,
`0 → 1 → 2 → 1 → 3` shortens to `0 → 1 → 3`. The endpoints stay the same
and no new vertex appears. A walk that avoided a checkpoint still avoids it.

Start at `prune` for that argument. `paths_iff` describes a finite list of
paths with no repeated vertices. `simple_witness` connects the two results,
which lets `shortest`, `checkpoint` and `covered` compare that list with all
walks. The final results deal with components and topological order.

Traces here list vertices **last visit first**. The first example above
is stored as `[3, 1, 2, 1, 0]`. Prepending one vertex represents taking one
more step. The Rust implementation can use different traversal algorithms.
-/

namespace Graaf.Analysis

/--
`Trace g s t xs` records the visited vertices on a walk from `s` to `t`,
including both endpoints. A trace of `n` edges has `n + 1` entries.
-/
inductive Trace (g : Graph) (s : Nat) : Nat → List Nat → Prop
  /-- Record the starting vertex before taking any steps. -/
  | start : Trace g s s [s]
  /-- Put the new destination at the front of the list of visits. -/
  | step {e : Edge} {xs : List Nat} :
      Trace g s e.src xs → e ∈ g.edges → Trace g s e.dst (e.dst :: xs)

variable {g : Graph} {s t u : Nat} {xs : List Nat}

/--
A reachable vertex has a trace, and forgetting the list of visits gives
a reachability proof. Both directions follow the walk one step at a time.
-/
theorem reachable : Reach g s t ↔ ∃ vs, Trace g s t vs := by
  constructor
  · intro h
    induction h with
    | start => exact ⟨_, .start⟩
    | step _ e ih =>
      obtain ⟨_, h⟩ := ih
      exact ⟨_, .step h e⟩
  · rintro ⟨vs,h⟩
    induction h with
    | start => exact .start
    | step _ e ih => exact .step ih e

/--
Stop a simple trace at a vertex it visits. The resulting trace is still
simple and contains at most as many visits, all from the original trace.
With visits in reverse order, stopping earlier drops entries from the front.
-/
private theorem firstVisit (p : Trace g s t xs) (seen : u ∈ xs) (nodup : xs.Nodup) :
    ∃ ys, Trace g s u ys ∧ ys.Nodup ∧ ys ⊆ xs ∧ ys.length ≤ xs.length := by
  induction p with
  | start =>
    simp at seen
    subst u
    exact ⟨_, .start, nodup, List.Subset.refl _, Nat.le_refl _⟩
  | @step e vs h edge ih =>
    rcases List.mem_cons.mp seen with rfl | earlier
    · exact ⟨_, .step h edge, nodup, List.Subset.refl _, Nat.le_refl _⟩
    obtain ⟨ys,path,uniq,sub,sz⟩ := ih earlier (List.nodup_cons.mp nodup).2
    exact ⟨ys,path,uniq,fun _ a => List.mem_cons_of_mem _ (sub a),Nat.le_succ_of_le sz⟩

/--
Every trace has a simple replacement with the same endpoints. The new
trace uses only vertices from the original and never increases length. `ys ⊆ xs` here
means membership, so it only talks about which vertices occur.
-/
theorem prune (p : Trace g s t xs) :
    ∃ ys, Trace g s t ys ∧ ys.Nodup ∧ ys ⊆ xs ∧ ys.length ≤ xs.length := by
  induction p with
  | start => exact ⟨_, .start, by simp, List.Subset.refl _, Nat.le_refl _⟩
  | @step e vs _ edge ih =>
    obtain ⟨ys,path,unique,sub,sz⟩ := ih
    -- The induction hypothesis has already simplified the prefix. If the
    -- destination occurs there, stop at that visit. Otherwise extend by one.
    by_cases h : e.dst ∈ ys
    · obtain ⟨zs,prev,ok,inc,len⟩ := firstVisit path h unique
      exact ⟨zs,prev,ok,fun _ a => List.mem_cons_of_mem _ (sub (inc a)),
        Nat.le_succ_of_le (Nat.le_trans len sz)⟩
    · exact ⟨_, .step path edge, List.nodup_cons.mpr ⟨h,unique⟩, List.cons_subset_cons _ sub,
        Nat.succ_le_succ sz⟩

/-- The only path using zero edges stays at its source and lists it once. -/
private def zero (s t : Nat) : List (List Nat) := if s = t then [[s]] else []

/--
Enumerate simple paths from `s` to `t` using at most the given number
of edges. Try each last edge into `t` and extend only prefixes that have
yet to visit `t`. Parallel edges can yield equal vertex lists.
-/
def paths (g : Graph) (s t : Nat) : Nat → List (List Nat)
  | 0 => zero s t
  | k+1 => zero s t ++ g.edges.flatMap fun e =>
    if e.dst = t then
      (paths g s e.src k).filterMap fun vs =>
        if t ∈ vs then none else some (t :: vs)
    else []

/-- A zero-step answer exists only for equal endpoints, and it is a singleton. -/
private theorem zero_mem : xs ∈ zero s t ↔ t = s ∧ xs = [s] := by
  by_cases h : s = t <;> simp [zero,h,Ne.symm]

/-- Even the empty walk visits its starting vertex. -/
private theorem hasVertex (p : Trace g s t xs) : 0 < xs.length := by
  cases p <;> simp

/--
Membership in `paths` means precisely a trace with distinct vertices and at
most `k + 1` visits. This specifies which traces occur. It leaves their
order and multiplicity open.
-/
theorem paths_iff (k : Nat) :
    xs ∈ paths g s t k ↔ Trace g s t xs ∧ xs.Nodup ∧ xs.length ≤ k+1 := by
  induction k generalizing t xs with
  | zero =>
    rw [paths, zero_mem]
    constructor
    · rintro ⟨rfl,rfl⟩
      exact ⟨.start, by simp, by simp⟩
    · rintro ⟨p,_,len⟩
      cases p with
      | start => exact ⟨rfl,rfl⟩
      | step path _ =>
        -- A nonempty step needs at least two visits, exceeding the zero-edge limit.
        have := hasVertex path
        simp only [List.length_cons] at len
        omega
  | succ k ih =>
    simp only [paths, List.mem_append, zero_mem, List.mem_flatMap]
    constructor
    -- Read the enumeration forwards. Either we stayed put or we chose a last edge.
    · rintro (⟨rfl,rfl⟩ | ⟨e,edge,h⟩)
      · exact ⟨.start,by simp,by simp⟩
      split at h
      next eq =>
        subst t
        obtain ⟨vs,prev,someVal⟩ := List.mem_filterMap.mp h
        split at someVal
        · contradiction
        next fresh =>
          cases someVal
          obtain ⟨p,uniq,len⟩ := ih.mp prev
          exact ⟨.step p edge,List.nodup_cons.mpr ⟨fresh,uniq⟩,Nat.succ_le_succ len⟩
      · contradiction
    -- Conversely, the last step of a simple trace must pass the freshness test.
    · rintro ⟨p,uniq,len⟩
      cases p with
      | start => exact .inl ⟨rfl,rfl⟩
      | @step e vs prev edge =>
        obtain ⟨fresh,rest⟩ := List.nodup_cons.mp uniq
        refine .inr ⟨e,edge,?_⟩
        simp only [↓reduceIte]
        exact List.mem_filterMap.mpr ⟨vs,ih.mpr ⟨prev,rest,Nat.le_of_succ_le_succ len⟩,by simp [fresh]⟩

/-- Valid endpoints and an in-range start put every visit in the graph's vertex range. -/
private theorem fits (valid : g.valid) (hr : s < g.size) (p : Trace g s t xs) :
    xs ⊆ List.range g.size := by
  induction p with
  | start => simp [hr]
  | step _ edge ih => exact List.cons_subset.mpr ⟨List.mem_range.mpr (Graph.endpoints valid edge).2, ih⟩

/--
For a valid graph and start, the enumeration with `g.size` steps includes
a simple replacement for every trace. Distinct in-range vertices fit in
`g.size` entries, so the step allowance is ample.
-/
theorem simple_witness (valid : g.valid) (hr : s < g.size) (p : Trace g s t xs) :
    ∃ vs ∈ paths g s t g.size, vs ⊆ xs ∧ vs.length ≤ xs.length := by
  obtain ⟨vs,q,uniq,sub,len⟩ := prune p
  -- A list without repeats cannot be longer than the range containing it.
  have limit := uniq.length_le_of_subset (fits valid hr q)
  rw [List.length_range] at limit
  exact ⟨vs,(paths_iff _).mpr ⟨q,uniq,Nat.le_succ_of_le limit⟩,sub,len⟩

/--
If a candidate is no longer than any enumerated path, it is no longer
than any trace. Apply `simple_witness` to the competing trace. To claim
a shortest path, the caller must also show the candidate is a path.
-/
theorem shortest (valid : g.valid) (hr : s < g.size)
    (best : ∀ vs ∈ paths g s t g.size, xs.length ≤ vs.length)
    {ys : List Nat} (other : Trace g s t ys) : xs.length ≤ ys.length := by
  obtain ⟨vs,mem,_,len⟩ := simple_witness valid hr other
  exact Nat.le_trans (best vs mem) len

/--
A vertex occurs on all enumerated paths exactly when it occurs on every
trace. Both statements are vacuously true if the target is unreachable.
For a mandatory checkpoint, check reachability as well.
-/
theorem checkpoint (valid : g.valid) (hr : s < g.size) :
    (∀ vs ∈ paths g s t g.size, u ∈ vs) ↔ (∀ vs, Trace g s t vs → u ∈ vs) := by
  constructor
  · intro all vs p
    obtain ⟨ys,mem,sub,_⟩ := simple_witness valid hr p
    -- Pruning introduces no visits, so this checkpoint was on the original trace too.
    exact sub (all ys mem)
  · exact fun all vs mem => all vs ((paths_iff _).mp mem).1

/-- Remove every edge entering `u`. Keep the vertex and its other outgoing edges. -/
def without (g : Graph) (u : Nat) : Graph :=
  ⟨g.size, g.edges.filter fun e => e.dst != u⟩

/--
When `s ≠ u`, a path survives removal of edges into `u` exactly when there
is a trace avoiding `u`. If the walk started at `u`, it would already have
visited the checkpoint before traversing an edge.
-/
theorem bypass (start : s ≠ u) :
    Reach (without g u) s t ↔ ∃ vs, Trace g s t vs ∧ u ∉ vs := by
  constructor
  · intro h
    induction h with
    | start => exact ⟨_, .start, by simp [Ne.symm start]⟩
    | @step e _ member ih =>
      obtain ⟨vs,p,miss⟩ := ih
      obtain ⟨edge,keep⟩ := List.mem_filter.mp member
      -- Every retained edge ends away from the checkpoint.
      have ne : e.dst ≠ u := by simpa using keep
      exact ⟨_, .step p edge, by simp [Ne.symm ne,miss]⟩
  · rintro ⟨vs,p,miss⟩
    induction p with
    | start => exact .start
    | step _ edge ih =>
      simp only [List.mem_cons,not_or] at miss
      -- The prefix avoided `u`, and the last edge also survives the filter.
      exact .step (ih miss.2) (List.mem_filter.mpr ⟨edge, by simp [Ne.symm miss.1]⟩)

/--
With a valid graph and start, the finite enumeration is nonempty exactly for reachable targets.
-/
theorem covered (valid : g.valid) (hr : s < g.size) :
    Reach g s t ↔ ∃ vs, vs ∈ paths g s t g.size := by
  constructor
  · intro live
    obtain ⟨_,p⟩ := reachable.mp live
    obtain ⟨vs,mem,_⟩ := simple_witness valid hr p
    exact ⟨vs,mem⟩
  · rintro ⟨vs,mem⟩
    exact reachable.mpr ⟨vs,((paths_iff _).mp mem).1⟩

/-- Join paths at a common endpoint by extending the first with the steps of the second. -/
private theorem trans (a : Reach g s t) (b : Reach g t u) : Reach g s u := by
  induction b with
  | start => exact a
  | step _ e ih => exact .step ih e

/--
Mutual reachability partitions vertices into strongly connected components.
Zero steps give reflexivity, exchanging directions gives symmetry, and
joining paths in both directions gives transitivity.
-/
theorem components (graph : Graph) :
    Equivalence (fun v w => Reach graph v w ∧ Reach graph w v) := by
  exact ⟨fun _ => ⟨.start,.start⟩, fun h => h.symm,
    fun a b => ⟨trans a.1 b.1,trans b.2 a.2⟩⟩

/--
If every edge strictly increases a natural-number position, a walk of `n`
steps gains at least `n` positions. Each edge contributes at least one.
-/
theorem forward_order (position : Nat → Nat)
    (advances : ∀ e ∈ g.edges, position e.src < position e.dst)
    {n k : Nat} (w : Walk g s t n k) : position s + n ≤ position t := by
  induction w with
  | start => simp
  | step _ edge ih =>
    have := advances _ edge
    omega

/--
A positive-length closed walk rules out any ordering that moves forward
on every edge. `forward_order` would put the start strictly after itself.
-/
theorem cycle_refutes_order {n k : Nat} (w : Walk g s s (n+1) k) :
    ¬ ∃ position : Nat → Nat, ∀ e ∈ g.edges, position e.src < position e.dst := by
  rintro ⟨pos,order⟩
  have := forward_order pos order w
  omega

end Graaf.Analysis
