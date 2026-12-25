import Graaf.Outcomes

/-! A reference decision procedure. Grow the set of arrivals one hop at a time.
The Rust implementation can use a queue and compact indices instead. -/
namespace Graaf

private def within (rules : List Transition) (entry : Nat) : Nat → List State
  | 0 => [(entry,false)]
  | n+1 =>
    let seen := within rules entry n
    (seen ++ rules.flatMap fun e =>
      [false,true].filterMap fun b =>
        if (e.src,b) ∈ seen then some (e.next b) else none).eraseDups

private theorem next_mem {rules : List Transition} {entry n : Nat} {s : State} :
    s ∈ within rules entry (n+1) ↔
      s ∈ within rules entry n ∨
      ∃ e ∈ rules, ∃ b, (e.src,b) ∈ within rules entry n ∧ e.next b = s := by
  simp only [within, List.mem_eraseDups, List.mem_append, List.mem_flatMap,
    List.mem_filterMap]
  apply or_congr Iff.rfl
  apply exists_congr
  intro e
  apply and_congr_right
  intro _
  apply exists_congr
  intro b
  by_cases reached : (e.src,b) ∈ within rules entry n <;> cases b <;> simp [reached]

private theorem start_mem (rules : List Transition) (entry n : Nat) :
    (entry,false) ∈ within rules entry n := by
  induction n with
  | zero => simp [within]
  | succ _ ih => exact next_mem.mpr (.inl ih)

private theorem within_sound {rules : List Transition} {entry n : Nat} {s : State}
    (mem : s ∈ within rules entry n) : Arrives rules entry s := by
  induction n generalizing s with
  | zero =>
    simp [within] at mem
    exact mem ▸ Arrives.start
  | succ _ ih =>
    rcases next_mem.mp mem with prev | ⟨e,member,b,prev,rfl⟩
    · exact ih prev
    · exact Arrives.step (ih prev) member

-- A missed arrival forces a fresh discovery in each preceding round.
private theorem growth {rules : List Transition} {entry n : Nat} {s : State}
    (live : Arrives rules entry s) (missing : s ∉ within rules entry n) :
    ∃ seen : List State, seen.Nodup ∧ seen.length = n + 1 ∧ seen ⊆ within rules entry n := by
  induction n with
  | zero => exact ⟨[(entry,false)], by simp, rfl, List.Subset.refl _⟩
  | succ n ih =>
    have subset : within rules entry n ⊆ within rules entry (n+1) :=
      fun _ h => next_mem.mpr (.inl h)
    obtain ⟨seen,distinct,len,sub⟩ := ih (fun h => missing (subset h))
    have fresh : ∃ t ∈ within rules entry (n+1), t ∉ within rules entry n := by
      apply Classical.byContradiction
      intro noneNew
      have all : ∀ t, Arrives rules entry t → t ∈ within rules entry n := by
        intro t run
        induction run with
        | start => exact start_mem _ _ _
        | @step e b _ member prev =>
          exact Classical.byContradiction (fun h =>
            noneNew ⟨_, next_mem.mpr (.inr ⟨e,member,b,prev,rfl⟩), h⟩)
      exact missing (subset (all s live))
    obtain ⟨t,reached,new⟩ := fresh
    exact ⟨t :: seen, List.nodup_cons.mpr ⟨fun h => new (sub h),distinct⟩,
      by simp [len],List.cons_subset.mpr ⟨reached,sub.trans subset⟩⟩

private def states (rules : List Transition) (entry : Nat) : List State :=
  (entry,false) :: rules.flatMap fun e => [e.next false,e.next true]

private theorem within_exact {rules : List Transition} {entry : Nat} {s : State} :
    s ∈ within rules entry (states rules entry).length ↔ Arrives rules entry s := by
  refine ⟨within_sound, fun live => ?_⟩
  apply Classical.byContradiction
  intro missing
  obtain ⟨seen,distinct,len,sub⟩ := growth live missing
  have fits : seen ⊆ states rules entry := by
    intro t mem
    cases within_sound (sub mem) with
    | start => exact List.mem_cons.mpr (.inl rfl)
    | @step e b _ member =>
      exact List.mem_cons.mpr (.inr (List.mem_flatMap.mpr ⟨e,member,by cases b <;> simp⟩))
  exact Nat.not_succ_le_self _ (len ▸ distinct.length_le_of_subset fits)

inductive Verdict where
  | holds
  | violation
  | unreachable
  deriving DecidableEq, Repr

def decideResult (events : List Event) (entry target producer : Nat) (port : String) : Verdict :=
  let rules := events.map (project producer port)
  let reached := within rules entry (states rules entry).length
  if (target,false) ∈ reached then .violation
  else if (target,true) ∈ reached then .holds
  else .unreachable

theorem holds_iff {events : List Event} {entry target producer : Nat} {port : String} :
    decideResult events entry target producer port = .holds ↔
      RequiresResult events entry target producer port := by
  rw [← requires_iff_latest]
  unfold decideResult Requires
  dsimp only
  split <;> (try split) <;> simp only [within_exact] at * <;> grind

theorem violation_iff {events : List Event} {entry target producer : Nat} {port : String} :
    decideResult events entry target producer port = .violation ↔
      ∃ last, Latest events entry producer target last ∧ last ≠ some port := by
  unfold decideResult
  dsimp only
  split <;> (try split) <;> simp only [within_exact, arrival_iff_latest, false_eq_decide_iff] at * <;> grind

theorem unreachable_iff {events : List Event} {entry target producer : Nat} {port : String} :
    decideResult events entry target producer port = .unreachable ↔
      ¬ ∃ last, Latest events entry producer target last := by
  unfold decideResult
  dsimp only
  split <;> (try split) <;> simp only [within_exact, arrival_iff_latest, false_eq_decide_iff,
    true_eq_decide_iff] at * <;> grind

end Graaf
