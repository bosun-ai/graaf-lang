import Graaf.Rank

/-! A specification independent of the indexed Rust searches. Vertex lists
run backwards so a step prepends a vertex in constant time. -/
namespace Graaf.Analysis

inductive Trace (g : Graph) (s : Nat) : Nat → List Nat → Prop
  | start : Trace g s s [s]
  | step {e : Edge} {xs : List Nat} :
      Trace g s e.src xs → e ∈ g.edges → Trace g s e.dst (e.dst :: xs)

variable {g : Graph} {s t u : Nat} {xs : List Nat}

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

/-- Removing repeated visits never adds a vertex or increases length. -/
theorem prune (p : Trace g s t xs) :
    ∃ ys, Trace g s t ys ∧ ys.Nodup ∧ ys ⊆ xs ∧ ys.length ≤ xs.length := by
  induction p with
  | start => exact ⟨_, .start, by simp, List.Subset.refl _, Nat.le_refl _⟩
  | @step e vs _ edge ih =>
    obtain ⟨ys,path,unique,sub,sz⟩ := ih
    by_cases h : e.dst ∈ ys
    · obtain ⟨zs,prev,ok,inc,len⟩ := firstVisit path h unique
      exact ⟨zs,prev,ok,fun _ a => List.mem_cons_of_mem _ (sub (inc a)),
        Nat.le_succ_of_le (Nat.le_trans len sz)⟩
    · exact ⟨_, .step path edge, List.nodup_cons.mpr ⟨h,unique⟩, List.cons_subset_cons _ sub,
        Nat.succ_le_succ sz⟩

private def zero (s t : Nat) : List (List Nat) := if s = t then [[s]] else []

/-- Enumerate vertex-simple traces up to the supplied edge count. -/
def paths (g : Graph) (s t : Nat) : Nat → List (List Nat)
  | 0 => zero s t
  | k+1 => zero s t ++ g.edges.flatMap fun e =>
    if e.dst = t then
      (paths g s e.src k).filterMap fun vs =>
        if t ∈ vs then none else some (t :: vs)
    else []

private theorem zero_mem : xs ∈ zero s t ↔ t = s ∧ xs = [s] := by
  by_cases h : s = t <;> simp [zero,h,Ne.symm]

private theorem hasVertex (p : Trace g s t xs) : 0 < xs.length := by
  cases p <;> simp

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
        have := hasVertex path
        simp only [List.length_cons] at len
        omega
  | succ k ih =>
    simp only [paths, List.mem_append, zero_mem, List.mem_flatMap]
    constructor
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
    · rintro ⟨p,uniq,len⟩
      cases p with
      | start => exact .inl ⟨rfl,rfl⟩
      | @step e vs prev edge =>
        obtain ⟨fresh,rest⟩ := List.nodup_cons.mp uniq
        refine .inr ⟨e,edge,?_⟩
        simp only [↓reduceIte]
        exact List.mem_filterMap.mpr ⟨vs,ih.mpr ⟨prev,rest,Nat.le_of_succ_le_succ len⟩,by simp [fresh]⟩

private theorem fits (valid : g.valid) (hr : s < g.size) (p : Trace g s t xs) :
    xs ⊆ List.range g.size := by
  induction p with
  | start => simp [hr]
  | step _ edge ih => exact List.cons_subset.mpr ⟨List.mem_range.mpr (Graph.endpoints valid edge).2, ih⟩

theorem simple_witness (valid : g.valid) (hr : s < g.size) (p : Trace g s t xs) :
    ∃ vs ∈ paths g s t g.size, vs ⊆ xs ∧ vs.length ≤ xs.length := by
  obtain ⟨vs,q,uniq,sub,len⟩ := prune p
  have limit := uniq.length_le_of_subset (fits valid hr q)
  rw [List.length_range] at limit
  exact ⟨vs,(paths_iff _).mpr ⟨q,uniq,Nat.le_succ_of_le limit⟩,sub,len⟩

theorem shortest (valid : g.valid) (hr : s < g.size)
    (best : ∀ vs ∈ paths g s t g.size, xs.length ≤ vs.length)
    {ys : List Nat} (other : Trace g s t ys) : xs.length ≤ ys.length := by
  obtain ⟨vs,mem,_,len⟩ := simple_witness valid hr other
  exact Nat.le_trans (best vs mem) len

theorem checkpoint (valid : g.valid) (hr : s < g.size) :
    (∀ vs ∈ paths g s t g.size, u ∈ vs) ↔ (∀ vs, Trace g s t vs → u ∈ vs) := by
  constructor
  · intro all vs p
    obtain ⟨ys,mem,sub,_⟩ := simple_witness valid hr p
    exact sub (all ys mem)
  · exact fun all vs mem => all vs ((paths_iff _).mp mem).1

def without (g : Graph) (u : Nat) : Graph :=
  ⟨g.size, g.edges.filter fun e => e.dst != u⟩

/-- Deleting incoming edges to a checkpoint finds exactly the bypasses,
provided the start itself is not that checkpoint. -/
theorem bypass (start : s ≠ u) :
    Reach (without g u) s t ↔ ∃ vs, Trace g s t vs ∧ u ∉ vs := by
  constructor
  · intro h
    induction h with
    | start => exact ⟨_, .start, by simp [Ne.symm start]⟩
    | @step e _ member ih =>
      obtain ⟨vs,p,miss⟩ := ih
      obtain ⟨edge,keep⟩ := List.mem_filter.mp member
      have ne : e.dst ≠ u := by simpa using keep
      exact ⟨_, .step p edge, by simp [Ne.symm ne,miss]⟩
  · rintro ⟨vs,p,miss⟩
    induction p with
    | start => exact .start
    | step _ edge ih =>
      simp only [List.mem_cons,not_or] at miss
      exact .step (ih miss.2) (List.mem_filter.mpr ⟨edge, by simp [Ne.symm miss.1]⟩)

theorem covered (valid : g.valid) (hr : s < g.size) :
    Reach g s t ↔ ∃ vs, vs ∈ paths g s t g.size := by
  constructor
  · intro live
    obtain ⟨_,p⟩ := reachable.mp live
    obtain ⟨vs,mem,_⟩ := simple_witness valid hr p
    exact ⟨vs,mem⟩
  · rintro ⟨vs,mem⟩
    exact reachable.mpr ⟨vs,((paths_iff _).mp mem).1⟩

private theorem trans (a : Reach g s t) (b : Reach g t u) : Reach g s u := by
  induction b with
  | start => exact a
  | step _ e ih => exact .step ih e

/-- The mutual-reachability classes define the strong components. -/
theorem components (graph : Graph) :
    Equivalence (fun v w => Reach graph v w ∧ Reach graph w v) := by
  exact ⟨fun _ => ⟨.start,.start⟩, fun h => h.symm,
    fun a b => ⟨trans a.1 b.1,trans b.2 a.2⟩⟩

theorem forward_order (position : Nat → Nat)
    (advances : ∀ e ∈ g.edges, position e.src < position e.dst)
    {n k : Nat} (w : Walk g s t n k) : position s + n ≤ position t := by
  induction w with
  | start => simp
  | step _ edge ih =>
    have := advances _ edge
    omega

theorem cycle_refutes_order {n k : Nat} (w : Walk g s s (n+1) k) :
    ¬ ∃ position : Nat → Nat, ∀ e ∈ g.edges, position e.src < position e.dst := by
  rintro ⟨pos,order⟩
  have := forward_order pos order w
  omega

end Graaf.Analysis
