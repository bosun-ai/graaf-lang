import Std

/-!
# Does one fact hold on every arrival?

For `publish requires review.pass`, the fact is “the latest review passed”.
Start with `false`. A pass sets it to `true`, a failed retry clears it and
an unrelated step leaves it alone. The host lists every possible transition.
Two transitions between the same vertices can have different effects.

Think of two copies of each vertex, one for each truth value. To prove
the requirement, give a route to `(publish, true)` and a closed set of
states that keeps `(publish, false)` out. To disprove it at a reachable
target, give a single route to `(publish, false)`.

`requires_sound` explains why this evidence is enough. `requires_complete`
shows why finite evidence exists even if the graph has loops. See
`Outcomes.lean` for how actual results give rise to these three effects.
-/

namespace Graaf

/-- How taking a transition changes the fact we are checking. -/
inductive Effect where
  /-- Preserve the previous value, for example when another producer runs. -/
  | keep
  /-- Set the fact to true regardless of its previous value. -/
  | establish
  /-- Set it to false, even after an earlier success. -/
  | clear

/-- Compute the truth value after this effect from the value before it. -/
def Effect.apply : Effect → Bool → Bool
  | .keep, prior => prior
  | .establish, _ => true
  | .clear, _ => false

/-- One possible step, with its effect on the chosen fact. -/
structure Transition where
  /-- Vertex where this step begins. -/
  src : Nat
  /-- Vertex reached by this step. -/
  dst : Nat
  /-- Change to the fact when this step is taken. -/
  effect : Effect

/-- The current vertex and whether the fact holds on arrival. -/
abbrev State := Nat × Bool

/-- Move to the destination and update the fact. The caller checks the source. -/
def Transition.next (e : Transition) (prior : Bool) : State :=
  (e.dst, e.effect.apply prior)

/--
`Arrives rules entry s` means some finite sequence of transitions leads to
state `s`. The same vertex can be reached with both truth values.
-/
inductive Arrives (rules : List Transition) (entry : Nat) : State → Prop
  /-- At entry the fact has yet to be established. -/
  | start : Arrives rules entry (entry,false)
  /-- Extend an arrival by any listed transition leaving the current vertex. -/
  | step {e : Transition} {b : Bool} :
      Arrives rules entry (e.src,b) → e ∈ rules → Arrives rules entry (e.next b)

/--
At least one arrival has the fact and no arrival lacks it. A disconnected
target fails the first condition. Reaching the target both ways fails the second.
-/
def Requires (rules : List Transition) (entry target : Nat) : Prop :=
  Arrives rules entry (target,true) ∧ ¬ Arrives rules entry (target,false)

/--
Replay a list of positions in `rules` from a given state. Return `none` if
a position is missing or the next transition leaves a different vertex.
One graph edge can give rise to several positions here.
-/
def trace (rules : List Transition) : State → List Nat → Option State
  | state, [] => some state
  | state, i :: tail =>
    match rules[i]? with
    | none => none
    | some e => if e.src = state.1 then trace rules (e.next state.2) tail else none

/--
Successful replay from a reachable state ends at a reachable state.
After each step the induction hypothesis applies to the new state.
-/
private theorem trace_sound {rules : List Transition} {entry : Nat} {s t : State}
    {route : List Nat} (prior : Arrives rules entry s) (ok : trace rules s route = some t) :
    Arrives rules entry t := by
  induction route generalizing s with
  | nil =>
    simp only [trace, Option.some.injEq] at ok
    exact ok ▸ prior
  | cons i tail ih =>
    rw [trace] at ok
    split at ok
    · contradiction
    next e get =>
      split at ok
      next h =>
        have prev : Arrives rules entry (e.src,s.2) := by simpa [h] using prior
        exact ih (Arrives.step prev (List.mem_of_getElem? get)) ok
      · contradiction

/-- After a successful prefix, replay the suffix with the updated vertex and fact. -/
private theorem trace_append {rules : List Transition} {s t : State} {route : List Nat}
    (ok : trace rules s route = some t) (tail : List Nat) :
    trace rules s (route ++ tail) = trace rules t tail := by
  induction route generalizing s with
  | nil =>
    simp [trace] at ok
    simp [ok]
  | cons i rest ih =>
    rw [trace] at ok
    rw [List.cons_append, trace]
    split at ok
    · contradiction
    next e get =>
      split at ok
      next h => simpa [get, h] using ih ok
      · contradiction

/--
Every arrival has a finite trace. Build it by appending the position of
the last transition to a trace for the preceding state.
-/
private theorem trace_complete {rules : List Transition} {entry : Nat} {s : State}
    (reached : Arrives rules entry s) : ∃ route, trace rules (entry,false) route = some s := by
  induction reached with
  | start => exact ⟨[], rfl⟩
  | @step e b _ member ih =>
    -- Membership gives an actual position we can store in the trace.
    obtain ⟨i,get⟩ := List.getElem?_of_mem member
    obtain ⟨route,ok⟩ := ih
    refine ⟨route ++ [i], ?_⟩
    rw [trace_append ok]
    simp [trace, get]

/--
If the source with value `b` is inside, the resulting state must be inside
too. A source outside the set imposes no condition for that value.
-/
def preserves (inside : List State) (e : Transition) (b : Bool) : Prop :=
  (e.src,b) ∈ inside → e.next b ∈ inside

/-- Let Lean decide `preserves` by testing membership in the finite state list. -/
instance (inside : List State) (e : Transition) (b : Bool) : Decidable (preserves inside e b) := by
  unfold preserves
  infer_instance

/--
Replay a positive trace and check a closed set of states. It must include
the initial state and exclude the bad arrival. Extra states are harmless
as long as every transition preserves the set for both input values.
-/
def verifyRequires (rules : List Transition) (entry target : Nat)
    (route : List Nat) (inside : List State) : Bool :=
  (trace rules (entry,false) route == some (target,true)) &&
    decide ((entry,false) ∈ inside ∧ (target,false) ∉ inside) &&
    rules.all (fun e => decide (preserves inside e false ∧ preserves inside e true))

/-- Check whether the given trace reaches the target with the fact absent. -/
def verifyViolation (rules : List Transition) (entry target : Nat) (route : List Nat) : Bool :=
  trace rules (entry,false) route == some (target,false)

/--
An accepted certificate establishes the requirement. The trace supplies
one good arrival. Closure forces every arrival into `inside`, where the
bad state is explicitly excluded.
-/
theorem requires_sound {rules : List Transition} {entry target : Nat}
    {route : List Nat} {inside : List State}
    (ok : verifyRequires rules entry target route inside) : Requires rules entry target := by
  simp only [verifyRequires, Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq, List.all_eq_true] at ok
  obtain ⟨⟨positive,start,excluded⟩,closed⟩ := ok
  -- Prove closure along an arbitrary run, independently of the supplied route.
  have invariant : ∀ s, Arrives rules entry s → s ∈ inside := by
    intro s run
    induction run with
    | start => exact start
    | @step e b _ member ih =>
      -- Choose the closure check for the value before this step.
      cases b with
      | false => exact (closed e member).1 ih
      | true => exact (closed e member).2 ih
  exact ⟨trace_sound Arrives.start positive, fun bad => excluded (invariant _ bad)⟩

/--
Every true requirement has a certificate. Choose a trace to a good arrival
and take the reachable states as `inside`. Only the initial state and the
two possible outputs per transition need consideration.
-/
theorem requires_complete {rules : List Transition} {entry target : Nat}
    (good : Requires rules entry target) :
    ∃ route inside, verifyRequires rules entry target route inside = true := by
  classical
  obtain ⟨route,positive⟩ := trace_complete good.1
  -- A nonempty run ends with some transition applied to either false or true.
  let states := (entry,false) :: rules.flatMap (fun e => [e.next false,e.next true])
  -- Use classical reasoning to select the reachable states. Decision.lean computes them.
  let inside := states.filter (fun s => decide (Arrives rules entry s))
  have mem : ∀ s, s ∈ inside ↔ Arrives rules entry s := by
    intro s
    simp only [inside, List.mem_filter, decide_eq_true_eq]
    refine ⟨And.right, fun reached => ⟨?_,reached⟩⟩
    cases reached with
    | start => exact List.mem_cons.mpr (.inl rfl)
    | @step e b _ member =>
      exact List.mem_cons.mpr (.inr (List.mem_flatMap.mpr ⟨e,member,by cases b <;> simp⟩))
  -- Turn membership back into an arrival, take the step, then turn it back into membership.
  have closed : ∀ e ∈ rules, ∀ b, preserves inside e b :=
    fun e member b h => (mem _).mpr (Arrives.step ((mem _).mp h) member)
  refine ⟨route,inside, ?_⟩
  simp only [verifyRequires, Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq, List.all_eq_true]
  exact ⟨⟨positive, (mem _).mpr Arrives.start, fun h => good.2 ((mem _).mp h)⟩,
    fun e he => ⟨closed e he false,closed e he true⟩⟩

/-- One replayed bad arrival refutes the requirement even if other arrivals are good. -/
theorem violation_sound {rules : List Transition} {entry target : Nat} {route : List Nat}
    (ok : verifyViolation rules entry target route) : ¬ Requires rules entry target := by
  simp only [verifyViolation, beq_iff_eq] at ok
  exact fun good => good.2 (trace_sound Arrives.start ok)

/--
A failed requirement at a reachable target has a bad trace. The assumption
`live` matters because no trace can end at a disconnected target.
-/
theorem violation_complete {rules : List Transition} {entry target : Nat}
    (live : ∃ b, Arrives rules entry (target,b)) (bad : ¬ Requires rules entry target) :
    ∃ route, verifyViolation rules entry target route = true := by
  have failure : Arrives rules entry (target,false) := by
    obtain ⟨b,run⟩ := live
    cases b with
    | false => exact run
    -- If the known arrival is good, excluding every bad arrival would prove `Requires`.
    | true => exact Classical.byContradiction (fun h => bad ⟨run,h⟩)
  obtain ⟨route,ok⟩ := trace_complete failure
  exact ⟨route, by simp [verifyViolation, ok]⟩

end Graaf
