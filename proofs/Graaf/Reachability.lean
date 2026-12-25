import Std

/-! The topology after ID resolution. The caller marks edges for one claim,
for example successful approvals or transitions that consume a budget.
Reachability ignores those marks. -/
namespace Graaf

structure Edge where
  src : Nat
  dst : Nat
  marked : Bool
  deriving DecidableEq, Repr

structure Graph where
  size : Nat
  edges : List Edge
  deriving Repr

def Graph.valid (g : Graph) : Bool :=
  g.edges.all fun e => decide (e.src < g.size ∧ e.dst < g.size)

theorem Graph.endpoints {g : Graph} (ok : g.valid) {e : Edge} (he : e ∈ g.edges) :
    e.src < g.size ∧ e.dst < g.size :=
  of_decide_eq_true (List.all_eq_true.mp ok e he)

/-- A finite directed path. A path of length zero reaches the root. -/
inductive Reach (g : Graph) (root : Nat) : Nat → Prop
  | start : Reach g root root
  | step {e : Edge} : Reach g root e.src → e ∈ g.edges → Reach g root e.dst

def AllReachable (g : Graph) (root : Nat) : Prop :=
  ∀ v, v < g.size → Reach g root v

private theorem stays_inside {g : Graph} {root v : Nat} {inside : List Nat}
    (start : root ∈ inside) (closed : ∀ e ∈ g.edges, e.src ∈ inside → e.dst ∈ inside)
    (path : Reach g root v) : v ∈ inside := by
  induction path with
  | start => exact start
  | @step e _ edge ih => exact closed e edge ih

/-- Each tree index must discover a fresh vertex from an already reached source. -/
def replay (g : Graph) : List Nat → List Nat → Bool
  | seen, [] => (List.range g.size).all (fun v => seen.contains v)
  | seen, i :: tail =>
    match g.edges[i]? with
    | none => false
    | some e => if e.src ∈ seen ∧ e.dst ∉ seen then replay g (e.dst :: seen) tail else false

def verifyTree (g : Graph) (root : Nat) (tree : List Nat) : Bool :=
  g.valid && decide (root < g.size) && (tree.length + 1 == g.size) && replay g [root] tree

private theorem replay_sound {g : Graph} {root : Nat} {seen tree : List Nat}
    (paths : ∀ v ∈ seen, Reach g root v) (ok : replay g seen tree) :
    AllReachable g root := by
  induction tree generalizing seen with
  | nil =>
    intro v hv
    exact paths v (List.contains_iff_mem.mp (List.all_eq_true.mp ok v (List.mem_range.mpr hv)))
  | cons i tail ih =>
    rw [replay] at ok
    split at ok
    · contradiction
    next e get =>
      split at ok
      next h =>
        apply ih _ ok
        intro v hv
        rcases List.mem_cons.mp hv with rfl | old
        · exact Reach.step (paths e.src h.1) (List.mem_of_getElem? get)
        · exact paths v old
      · contradiction

theorem tree_sound {g : Graph} {root : Nat} {tree : List Nat}
    (ok : verifyTree g root tree) : AllReachable g root := by
  apply replay_sound _ (Bool.and_eq_true_iff.mp ok).2
  simp only [List.mem_singleton]
  rintro v rfl
  exact Reach.start

/-- A directed cut. The inside may safely overestimate what is reachable. -/
def verifyCut (g : Graph) (root target : Nat) (inside : List Nat) : Bool :=
  g.valid && decide (root < g.size ∧ target < g.size ∧ root ∈ inside ∧ target ∉ inside) &&
    g.edges.all (fun e => decide (e.src ∈ inside → e.dst ∈ inside))

theorem cut_sound {g : Graph} {root target : Nat} {inside : List Nat}
    (ok : verifyCut g root target inside) : ¬ Reach g root target := by
  simp only [verifyCut, Bool.and_eq_true, decide_eq_true_eq, List.all_eq_true] at ok
  obtain ⟨⟨_,_,_,start,excluded⟩,closed⟩ := ok
  exact fun path => excluded (stays_inside start closed path)

theorem cut_complete {g : Graph} {root target : Nat}
    (well : g.valid) (hr : root < g.size) (ht : target < g.size) (no : ¬ Reach g root target) :
    ∃ inside, verifyCut g root target inside = true := by
  classical
  refine ⟨(List.range g.size).filter (fun v => decide (Reach g root v)), ?_⟩
  simp only [verifyCut, Bool.and_eq_true, decide_eq_true_eq, List.all_eq_true,
    List.mem_filter, List.mem_range]
  refine ⟨⟨well,hr,ht,⟨hr,Reach.start⟩,fun h => no h.2⟩, ?_⟩
  exact fun e he src => ⟨(Graph.endpoints well he).2, Reach.step src.2 he⟩

/-- If any vertex is missing, some real edge must lead from seen to unseen. -/
private theorem frontier {g : Graph} {root : Nat} {seen : List Nat}
    (all : AllReachable g root) (first : root ∈ seen) (short : seen.length < g.size) :
    ∃ e ∈ g.edges, e.src ∈ seen ∧ e.dst ∉ seen := by
  apply Classical.byContradiction
  intro absent
  have closed : ∀ e ∈ g.edges, e.src ∈ seen → e.dst ∈ seen := by
    intro e he h
    apply Classical.byContradiction
    intro missing
    exact absent ⟨e,he,h,missing⟩
  have full : List.range g.size ⊆ seen := by
    intro v hv
    exact stays_inside first closed (all v (List.mem_range.mp hv))
  have large := List.nodup_range.length_le_of_subset full
  simp only [List.length_range] at large
  omega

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
    obtain ⟨i,get⟩ := List.getElem?_of_mem edge
    have inside : ∀ v ∈ e.dst :: seen, v < g.size := by
      intro v hv
      rcases List.mem_cons.mp hv with rfl | old
      · exact (Graph.endpoints well edge).2
      · exact inRange v old
    have next : (e.dst :: seen).length + left = g.size := by
      rw [List.length_cons]
      omega
    obtain ⟨tail,hlen,ok⟩ := ih (List.mem_cons_of_mem _ start)
      (List.nodup_cons.mpr ⟨fresh,unique⟩) inside next
    exact ⟨i :: tail, by simp [hlen], by simp [replay, get, src, fresh, ok]⟩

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
