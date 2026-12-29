import Graaf.Contracts

/-!
# Why does one bit suffice for a named result?

A host reports every result that can take a route. Suppose the question is
whether the most recent review passed. After a pass, a later failure and an
unknown review result both give the answer `false`. A build result leaves
the answer alone.

`Latest` remembers an actual result. `project` keeps only its effect on
the answer. First `next_result` shows the two descriptions agree for a
single event. Then `arrival_iff_latest` extends this to all finite runs.
Finally `requires_iff_latest` transfers the requirement itself.
-/

namespace Graaf

/-- One possible move and the result of the step that took it. -/
structure Event where
  /-- Producer of this event's result. -/
  src : Nat
  /-- Vertex reached after the result. -/
  dst : Nat
  /-- `some name` for a known result or `none` for an unknown result. -/
  result : Option String

/--
`Latest events entry producer v last` means some run reaches `v` with
`last` as the most recent result from `producer`. The update happens on
leaving the producer. Arriving at it alone leaves its previous result intact.
-/
inductive Latest (events : List Event) (entry producer : Nat) : Nat → Option String → Prop
  /-- No result has been observed at entry. -/
  | start : Latest events entry producer entry none
  /-- Replace the prior result only when leaving the producer we are tracking. -/
  | step {e : Event} {prior : Option String} :
      Latest events entry producer e.src prior → e ∈ events →
      Latest events entry producer e.dst (if e.src = producer then e.result else prior)

/--
At least one run reaches `target`, and on every such run the latest result
from `producer` is exactly `some port`. An unknown result cannot satisfy it.
-/
def RequiresResult (events : List Event) (entry target producer : Nat) (port : String) : Prop :=
  (∃ last, Latest events entry producer target last) ∧
  ∀ last, Latest events entry producer target last → last = some port

/--
Translate an event into a transition for one question. A matching producer
result establishes the fact. Any other result from that producer clears
it, including `none`. An event from any other vertex preserves it.
-/
def project (producer : Nat) (port : String) (e : Event) : Transition :=
  ⟨e.src, e.dst, if e.src = producer then
    (if e.result = some port then .establish else .clear) else .keep⟩

/--
Updating the bit gives the same answer as first updating the full result
and then comparing it with `some port`. Split first on who produced the
event, then on whether the result matched.
-/
private theorem next_result {producer : Nat} {port : String} {e : Event} {prior : Option String} :
    (project producer port e).next (decide (prior = some port)) =
      (e.dst, decide ((if e.src = producer then e.result else prior) = some port)) := by
  by_cases fromProducer : e.src = producer
  · by_cases matchesPort : e.result = some port <;>
      simp [project, Transition.next, Effect.apply, fromProducer, matchesPort]
  · simp [project, Transition.next, Effect.apply, fromProducer]

/--
A vertex and bit are reachable exactly when there is a run to that vertex
whose last result gives that bit. A false bit can stand for several results,
so the statement asks for one possible result.
-/
theorem arrival_iff_latest {events : List Event} {entry producer : Nat} {port : String}
    {s : State} :
    Arrives (events.map (project producer port)) entry s ↔
      ∃ last, Latest events entry producer s.1 last ∧ s.2 = decide (last = some port) := by
  constructor
  -- From a run of bits, recover one possible result history.
  · intro run
    induction run with
    | start => exact ⟨none, .start, rfl⟩
    | @step t b _ member ih =>
      -- Each projected transition came from at least one original event.
      obtain ⟨e, inEvents, rfl⟩ := List.mem_map.mp member
      obtain ⟨last, prev, eq⟩ := ih
      change b = decide (last = some port) at eq
      rw [eq, next_result]
      exact ⟨_, .step prev inEvents, rfl⟩
  -- Conversely, follow the same events and project the result at each step.
  · obtain ⟨node, flag⟩ := s
    rintro ⟨last, run, eq⟩
    change flag = decide (last = some port) at eq
    rw [eq]
    change Latest events entry producer node last at run
    clear eq
    induction run with
    | start => exact .start
    | @step e prior _ member ih =>
      -- Read the one-step equality backwards to obtain the transition we can take.
      rw [← next_result]
      exact .step ih (List.mem_map_of_mem member)

/--
Checking the single fact is equivalent to asking for the named result on
every arrival at a reachable target. This carries over both reachability
and the absence of a mismatching result.
-/
theorem requires_iff_latest {events : List Event} {entry target producer : Nat} {port : String} :
    Requires (events.map (project producer port)) entry target ↔
      RequiresResult events entry target producer port := by
  unfold Requires RequiresResult
  -- Translate the positive and the forbidden arrival separately.
  rw [arrival_iff_latest, arrival_iff_latest]
  simp only [eq_comm (a := true), eq_comm (a := false), decide_eq_true_eq, decide_eq_false_iff_not]
  constructor
  · rintro ⟨⟨last, run, _⟩, never⟩
    exact ⟨⟨last, run⟩, fun other reached =>
      Classical.byContradiction (fun wrong => never ⟨other, reached, wrong⟩)⟩
  · rintro ⟨⟨last, run⟩, every⟩
    exact ⟨⟨last, run, every _ run⟩, fun ⟨_, reached, wrong⟩ => wrong (every _ reached)⟩

end Graaf
