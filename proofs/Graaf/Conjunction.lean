import Graaf.Decision

/-!
# Can we check several required results one at a time?

Suppose shipping requires both authorization and a passing review. Finding
one run with authorization and a different run with a pass would tell us
too little. Each fact must hold on **every** run to shipping.

`History` lets us talk about both results on the very same run.
`requires_all_iff` changes “on every run, every fact holds” into “for
every fact, it holds on every run”. That switch lets `decideAll` reuse
the single-fact search without storing every combination of bits.
-/

namespace Graaf

/--
A run ending at a vertex, with all events stored newest first. The list
lets us look up the latest result for any producer on this particular run.
-/
inductive History (events : List Event) (entry : Nat) : Nat → List Event → Prop
  /-- At entry the event list is empty. -/
  | start : History events entry entry []
  /-- Add the event just taken at the front of the list. -/
  | step {e : Event} {past : List Event} :
      History events entry e.src past → e ∈ events →
      History events entry e.dst (e :: past)

/--
Take the first event from this producer in a newest-first history. Stop
even when its result is unknown. An older success would be stale.
-/
def mostRecent (producer : Nat) : List Event → Option String
  | [] => none
  | e :: past => if e.src = producer then e.result else mostRecent producer past

/--
Tracking one producer step by step gives exactly the results obtained by
reading its latest event from a history. One direction builds a history
and the other replays it.
-/
theorem latest_history {events : List Event} {entry producer target : Nat}
    {last : Option String} :
    Latest events entry producer target last ↔
      ∃ past, History events entry target past ∧ mostRecent producer past = last := by
  constructor
  · intro h
    induction h with
    | start => exact ⟨[], .start, rfl⟩
    | @step e prior _ member ih =>
      obtain ⟨past, run, rfl⟩ := ih
      exact ⟨e :: past, .step run member, rfl⟩
  · rintro ⟨past, run, rfl⟩
    induction run with
    | start => exact .start
    | step _ member ih => exact .step ih member

/-- A required result from one producer. -/
structure Fact where
  /-- Vertex whose latest event matters. -/
  producer : Nat
  /-- Result name that event must carry. -/
  port : String

/--
There is an arrival at the target, and on each arrival every listed fact
holds. Taking `first` separately ensures the list contains at least one fact.
-/
def RequiresAll (events : List Event) (entry target : Nat) (first : Fact)
    (more : List Fact) : Prop :=
  (∃ h, History events entry target h) ∧
  ∀ h, History events entry target h → ∀ f ∈ first :: more,
    mostRecent f.producer h = some f.port

/--
A joint requirement holds exactly when each single requirement holds.
The first fact supplies evidence of reachability in the reverse direction.
The empty list would lose that evidence.
-/
theorem requires_all_iff {events : List Event} {entry target : Nat}
    {first : Fact} {more : List Fact} :
    RequiresAll events entry target first more ↔
      ∀ f ∈ first :: more, RequiresResult events entry target f.producer f.port := by
  constructor
  · rintro ⟨⟨past, live⟩, all⟩ f member
    refine ⟨⟨_, latest_history.mpr ⟨past, live, rfl⟩⟩, ?_⟩
    intro last h
    -- Recover a history for this latest result, then apply the joint guarantee.
    obtain ⟨history, run, rfl⟩ := latest_history.mp h
    exact all history run f member
  · intro each
    -- Use the first fact only to show that at least one history exists.
    obtain ⟨last, reached⟩ := (each first (by simp)).1
    obtain ⟨past, live, _⟩ := latest_history.mp reached
    refine ⟨⟨past, live⟩, ?_⟩
    -- Now choose any history and any fact. Each individual guarantee covers this run.
    intro history run f member
    exact (each f member).2 _ (latest_history.mpr ⟨history, run, rfl⟩)

/--
Return true if every individual verdict is `holds`. Both a violation and
an unreachable target yield false here.
-/
def decideAll (events : List Event) (entry target : Nat) (first : Fact)
    (more : List Fact) : Bool :=
  (first :: more).all fun f =>
    decide (decideResult events entry target f.producer f.port = .holds)

/-- The Boolean check succeeds exactly for the history-based joint requirement. -/
theorem decide_all_iff {events : List Event} {entry target : Nat}
    {first : Fact} {more : List Fact} :
    decideAll events entry target first more = true ↔
      RequiresAll events entry target first more := by
  rw [requires_all_iff]
  simp only [decideAll, List.all_eq_true, decide_eq_true_eq, holds_iff]

end Graaf
