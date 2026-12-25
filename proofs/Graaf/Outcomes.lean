import Graaf.Contracts

/-! Compare the latest result itself with the one-bit fact used by a requirement.
The host supplies an event for every result that can take a route. -/
namespace Graaf

structure Event where
  src : Nat
  dst : Nat
  result : Option String

/-- At entry there is no previous result. A new attempt replaces the old result,
including when its outcome is unknown. All other steps leave the result alone. -/
inductive Latest (events : List Event) (entry producer : Nat) : Nat → Option String → Prop
  | start : Latest events entry producer entry none
  | step {e : Event} {prior : Option String} :
      Latest events entry producer e.src prior → e ∈ events →
      Latest events entry producer e.dst (if e.src = producer then e.result else prior)

/-- The target is live and every arrival has the requested latest result. -/
def RequiresResult (events : List Event) (entry target producer : Nat) (port : String) : Prop :=
  (∃ last, Latest events entry producer target last) ∧
  ∀ last, Latest events entry producer target last → last = some port

def project (producer : Nat) (port : String) (e : Event) : Transition :=
  ⟨e.src, e.dst, if e.src = producer then
    (if e.result = some port then .establish else .clear) else .keep⟩

private theorem next_result {producer : Nat} {port : String} {e : Event} {prior : Option String} :
    (project producer port e).next (decide (prior = some port)) =
      (e.dst, decide ((if e.src = producer then e.result else prior) = some port)) := by
  by_cases fromProducer : e.src = producer
  · by_cases matchesPort : e.result = some port <;>
      simp [project, Transition.next, Effect.apply, fromProducer, matchesPort]
  · simp [project, Transition.next, Effect.apply, fromProducer]

theorem arrival_iff_latest {events : List Event} {entry producer : Nat} {port : String}
    {s : State} :
    Arrives (events.map (project producer port)) entry s ↔
      ∃ last, Latest events entry producer s.1 last ∧ s.2 = decide (last = some port) := by
  constructor
  · intro run
    induction run with
    | start => exact ⟨none, .start, rfl⟩
    | @step t b _ member ih =>
      obtain ⟨e, inEvents, rfl⟩ := List.mem_map.mp member
      obtain ⟨last, prev, eq⟩ := ih
      change b = decide (last = some port) at eq
      rw [eq, next_result]
      exact ⟨_, .step prev inEvents, rfl⟩
  · obtain ⟨node, flag⟩ := s
    rintro ⟨last, run, eq⟩
    change flag = decide (last = some port) at eq
    rw [eq]
    change Latest events entry producer node last at run
    clear eq
    induction run with
    | start => exact .start
    | @step e prior _ member ih =>
      rw [← next_result]
      exact .step ih (List.mem_map_of_mem member)

theorem requires_iff_latest {events : List Event} {entry target producer : Nat} {port : String} :
    Requires (events.map (project producer port)) entry target ↔
      RequiresResult events entry target producer port := by
  unfold Requires RequiresResult
  rw [arrival_iff_latest, arrival_iff_latest]
  simp only [eq_comm (a := true), eq_comm (a := false), decide_eq_true_eq, decide_eq_false_iff_not]
  constructor
  · rintro ⟨⟨last, run, _⟩, never⟩
    exact ⟨⟨last, run⟩, fun other reached =>
      Classical.byContradiction (fun wrong => never ⟨other, reached, wrong⟩)⟩
  · rintro ⟨⟨last, run⟩, every⟩
    exact ⟨⟨last, run, every _ run⟩, fun ⟨_, reached, wrong⟩ => wrong (every _ reached)⟩

end Graaf
