import Graaf.Decision

/-! A list means all facts must hold on each single arrival. We can check
each projection separately without tracking a product of truth values. -/
namespace Graaf

/-- History retains the actual events, most recent first. -/
inductive History (events : List Event) (entry : Nat) : Nat → List Event → Prop
  | start : History events entry entry []
  | step {e : Event} {past : List Event} :
      History events entry e.src past → e ∈ events →
      History events entry e.dst (e :: past)

def mostRecent (producer : Nat) : List Event → Option String
  | [] => none
  | e :: past => if e.src = producer then e.result else mostRecent producer past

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

structure Fact where
  producer : Nat
  port : String

/-- One required head rules out the empty conjunction. -/
def RequiresAll (events : List Event) (entry target : Nat) (first : Fact)
    (more : List Fact) : Prop :=
  (∃ h, History events entry target h) ∧
  ∀ h, History events entry target h → ∀ f ∈ first :: more,
    mostRecent f.producer h = some f.port

theorem requires_all_iff {events : List Event} {entry target : Nat}
    {first : Fact} {more : List Fact} :
    RequiresAll events entry target first more ↔
      ∀ f ∈ first :: more, RequiresResult events entry target f.producer f.port := by
  constructor
  · rintro ⟨⟨past, live⟩, all⟩ f member
    refine ⟨⟨_, latest_history.mpr ⟨past, live, rfl⟩⟩, ?_⟩
    intro last h
    obtain ⟨history, run, rfl⟩ := latest_history.mp h
    exact all history run f member
  · intro each
    obtain ⟨last, reached⟩ := (each first (by simp)).1
    obtain ⟨past, live, _⟩ := latest_history.mp reached
    refine ⟨⟨past, live⟩, ?_⟩
    intro history run f member
    exact (each f member).2 _ (latest_history.mpr ⟨history, run, rfl⟩)

def decideAll (events : List Event) (entry target : Nat) (first : Fact)
    (more : List Fact) : Bool :=
  (first :: more).all fun f =>
    decide (decideResult events entry target f.producer f.port = .holds)

theorem decide_all_iff {events : List Event} {entry target : Nat}
    {first : Fact} {more : List Fact} :
    decideAll events entry target first more = true ↔
      RequiresAll events entry target first more := by
  rw [requires_all_iff]
  simp only [decideAll, List.all_eq_true, decide_eq_true_eq, holds_iff]

end Graaf
