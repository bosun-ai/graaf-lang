import Graaf.Outcomes

/-!
# Can a finite search cover every arrival, even with loops?

We want one of three answers about the latest result at the target. Look
for the target with the bit false first. A single such arrival settles the
question, even if another run reaches the same vertex with the bit true.

`within` starts with the entry and adds one step per round. A run can be
arbitrarily long, but its final state is either the initial state or one
of two outputs per transition. With `m` transitions that gives a list of
`1 + 2*m` candidates. If a reachable state were still missing after that
many rounds, `growth` would force more distinct states than fit in the list.

This is a simple reference search. The Rust queue can visit states in a
different order. The three theorems below `decideResult` specify the answer.
-/

namespace Graaf

/--
Collect states reachable in at most `n` transitions. Each round extends
only the previous round's states, keeps the old ones and removes duplicates.
-/
private def within (rules : List Transition) (entry : Nat) : Nat → List State
  | 0 => [(entry,false)]
  | n+1 =>
    let seen := within rules entry n
    (seen ++ rules.flatMap fun e =>
      [false,true].filterMap fun b =>
        if (e.src,b) ∈ seen then some (e.next b) else none).eraseDups

/--
A state belongs to the next round exactly when it was already present or
one transition leads to it from the previous round. This lets the proofs
reason about membership without depending on list order.
-/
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

/-- The initial state is present at round zero and survives every later round. -/
private theorem start_mem (rules : List Transition) (entry n : Nat) :
    (entry,false) ∈ within rules entry n := by
  induction n with
  | zero => simp [within]
  | succ _ ih => exact next_mem.mpr (.inl ih)

/--
Every reported state has an actual run. An old state keeps its run. A new
state gets one more transition after a run from the previous round.
-/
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

/--
If a reachable state is still missing after `n` rounds, the search has found
at least `n + 1` distinct states. We exhibit a list of that many discoveries,
starting with the entry and choosing one new state per round.
-/
private theorem growth {rules : List Transition} {entry n : Nat} {s : State}
    (live : Arrives rules entry s) (missing : s ∉ within rules entry n) :
    ∃ seen : List State, seen.Nodup ∧ seen.length = n + 1 ∧ seen ⊆ within rules entry n := by
  induction n with
  | zero => exact ⟨[(entry,false)], by simp, rfl, List.Subset.refl _⟩
  | succ n ih =>
    -- Earlier discoveries persist, so the state was missing in round `n` too.
    have subset : within rules entry n ⊆ within rules entry (n+1) :=
      fun _ h => next_mem.mpr (.inl h)
    obtain ⟨seen,distinct,len,sub⟩ := ih (fun h => missing (subset h))
    -- A round with no new states would already be closed under every transition.
    have fresh : ∃ t ∈ within rules entry (n+1), t ∉ within rules entry n := by
      apply Classical.byContradiction
      intro noneNew
      -- In that case induction on any run puts its end in the earlier round.
      have all : ∀ t, Arrives rules entry t → t ∈ within rules entry n := by
        intro t run
        induction run with
        | start => exact start_mem _ _ _
        | @step e b _ member prev =>
          exact Classical.byContradiction (fun h =>
            noneNew ⟨_, next_mem.mpr (.inr ⟨e,member,b,prev,rfl⟩), h⟩)
      -- Apply that conclusion to the very state we assumed was missing.
      exact missing (subset (all s live))
    -- This new state cannot be in our list of earlier discoveries.
    obtain ⟨t,reached,new⟩ := fresh
    exact ⟨t :: seen, List.nodup_cons.mpr ⟨fun h => new (sub h),distinct⟩,
      by simp [len],List.cons_subset.mpr ⟨reached,sub.trans subset⟩⟩

/--
List the initial state and both possible outputs per transition. This may
include duplicates and unreachable states. Its length is a safe round count.
-/
private def states (rules : List Transition) (entry : Nat) : List State :=
  (entry,false) :: rules.flatMap fun e => [e.next false,e.next true]

/--
After as many rounds as there are entries in `states`, the search contains
exactly the reachable states. A missed arrival would contradict `growth`
because all discoveries must fit in that same list.
-/
private theorem within_exact {rules : List Transition} {entry : Nat} {s : State} :
    s ∈ within rules entry (states rules entry).length ↔ Arrives rules entry s := by
  refine ⟨within_sound, fun live => ?_⟩
  apply Classical.byContradiction
  intro missing
  obtain ⟨seen,distinct,len,sub⟩ := growth live missing
  -- Examine the last step of each discovered state to locate it among the candidates.
  have fits : seen ⊆ states rules entry := by
    intro t mem
    cases within_sound (sub mem) with
    | start => exact List.mem_cons.mpr (.inl rfl)
    | @step e b _ member =>
      exact List.mem_cons.mpr (.inr (List.mem_flatMap.mpr ⟨e,member,by cases b <;> simp⟩))
  -- That would fit one more distinct state than the candidate list has entries.
  exact Nat.not_succ_le_self _ (len ▸ distinct.length_le_of_subset fits)

/-- What can happen on arrival at the target for one required result. -/
inductive Verdict where
  /-- The target is reachable and every arrival has the requested result. -/
  | holds
  /-- Some arrival lacks the requested result. -/
  | violation
  /-- No run reaches the target. -/
  | unreachable
  deriving DecidableEq, Repr

/--
Project one producer and port to a single bit, search, then check both
target states. Check `false` first so a good run cannot hide a bad one.
-/
def decideResult (events : List Event) (entry target producer : Nat) (port : String) : Verdict :=
  let rules := events.map (project producer port)
  let reached := within rules entry (states rules entry).length
  if (target,false) ∈ reached then .violation
  else if (target,true) ∈ reached then .holds
  else .unreachable

/--
The search reports success exactly when the target is reachable and the
latest result always matches. Use `within_exact` to replace each membership
test with its meaning, then `grind` resolves the possible combinations.
-/
theorem holds_iff {events : List Event} {entry target producer : Nat} {port : String} :
    decideResult events entry target producer port = .holds ↔
      RequiresResult events entry target producer port := by
  -- Work with the bit-level requirement, which names the two states tested below.
  rw [← requires_iff_latest]
  unfold decideResult Requires
  dsimp only
  split <;> (try split) <;> simp only [within_exact] at * <;> grind

/--
A violation means some run reaches the target with a different or absent
result. `arrival_iff_latest` turns the false bit into that witness.
-/
theorem violation_iff {events : List Event} {entry target producer : Nat} {port : String} :
    decideResult events entry target producer port = .violation ↔
      ∃ last, Latest events entry producer target last ∧ last ≠ some port := by
  unfold decideResult
  dsimp only
  split <;> (try split) <;> simp only [within_exact, arrival_iff_latest, false_eq_decide_iff] at * <;> grind

/--
The unreachable verdict means there is no run to the target with any last
result. An arrival with `none` would still count as an arrival.
-/
theorem unreachable_iff {events : List Event} {entry target producer : Nat} {port : String} :
    decideResult events entry target producer port = .unreachable ↔
      ¬ ∃ last, Latest events entry producer target last := by
  unfold decideResult
  dsimp only
  split <;> (try split) <;> simp only [within_exact, arrival_iff_latest, false_eq_decide_iff,
    true_eq_decide_iff] at * <;> grind

end Graaf
