import Std

/-! A host supplies transitions for ONE fact. A transition may establish the fact,
preserve it, or clear it. A route label alone makes no assertion about the fact. -/
namespace Graaf

inductive Effect where
  | keep
  | establish
  | clear

def Effect.apply : Effect → Bool → Bool
  | .keep, prior => prior
  | .establish, _ => true
  | .clear, _ => false

structure Transition where
  src : Nat
  dst : Nat
  effect : Effect

abbrev State := Nat × Bool

def Transition.next (e : Transition) (prior : Bool) : State :=
  (e.dst, e.effect.apply prior)

/-- The fact starts absent. Only the host's transition semantics can change it. -/
inductive Arrives (rules : List Transition) (entry : Nat) : State → Prop
  | start : Arrives rules entry (entry,false)
  | step {e : Transition} {b : Bool} :
      Arrives rules entry (e.src,b) → e ∈ rules → Arrives rules entry (e.next b)

/-- A live destination where the fact holds on every arrival. -/
def Requires (rules : List Transition) (entry target : Nat) : Prop :=
  Arrives rules entry (target,true) ∧ ¬ Arrives rules entry (target,false)

def trace (rules : List Transition) : State → List Nat → Option State
  | state, [] => some state
  | state, i :: tail =>
    match rules[i]? with
    | none => none
    | some e => if e.src = state.1 then trace rules (e.next state.2) tail else none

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

private theorem trace_complete {rules : List Transition} {entry : Nat} {s : State}
    (reached : Arrives rules entry s) : ∃ route, trace rules (entry,false) route = some s := by
  induction reached with
  | start => exact ⟨[], rfl⟩
  | @step e b _ member ih =>
    obtain ⟨i,get⟩ := List.getElem?_of_mem member
    obtain ⟨route,ok⟩ := ih
    refine ⟨route ++ [i], ?_⟩
    rw [trace_append ok]
    simp [trace, get]

/-- A set of possible states may overestimate the true arrivals. -/
def preserves (inside : List State) (e : Transition) (b : Bool) : Prop :=
  (e.src,b) ∈ inside → e.next b ∈ inside

instance (inside : List State) (e : Transition) (b : Bool) : Decidable (preserves inside e b) := by
  unfold preserves
  infer_instance

def verifyRequires (rules : List Transition) (entry target : Nat)
    (route : List Nat) (inside : List State) : Bool :=
  (trace rules (entry,false) route == some (target,true)) &&
    decide ((entry,false) ∈ inside ∧ (target,false) ∉ inside) &&
    rules.all (fun e => decide (preserves inside e false ∧ preserves inside e true))

def verifyViolation (rules : List Transition) (entry target : Nat) (route : List Nat) : Bool :=
  trace rules (entry,false) route == some (target,false)

theorem requires_sound {rules : List Transition} {entry target : Nat}
    {route : List Nat} {inside : List State}
    (ok : verifyRequires rules entry target route inside) : Requires rules entry target := by
  simp only [verifyRequires, Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq, List.all_eq_true] at ok
  obtain ⟨⟨positive,start,excluded⟩,closed⟩ := ok
  have invariant : ∀ s, Arrives rules entry s → s ∈ inside := by
    intro s run
    induction run with
    | start => exact start
    | @step e b _ member ih =>
      cases b with
      | false => exact (closed e member).1 ih
      | true => exact (closed e member).2 ih
  exact ⟨trace_sound Arrives.start positive, fun bad => excluded (invariant _ bad)⟩

theorem requires_complete {rules : List Transition} {entry target : Nat}
    (good : Requires rules entry target) :
    ∃ route inside, verifyRequires rules entry target route inside = true := by
  classical
  obtain ⟨route,positive⟩ := trace_complete good.1
  let states := (entry,false) :: rules.flatMap (fun e => [e.next false,e.next true])
  let inside := states.filter (fun s => decide (Arrives rules entry s))
  have mem : ∀ s, s ∈ inside ↔ Arrives rules entry s := by
    intro s
    simp only [inside, List.mem_filter, decide_eq_true_eq]
    refine ⟨And.right, fun reached => ⟨?_,reached⟩⟩
    cases reached with
    | start => exact List.mem_cons.mpr (.inl rfl)
    | @step e b _ member =>
      exact List.mem_cons.mpr (.inr (List.mem_flatMap.mpr ⟨e,member,by cases b <;> simp⟩))
  have closed : ∀ e ∈ rules, ∀ b, preserves inside e b :=
    fun e member b h => (mem _).mpr (Arrives.step ((mem _).mp h) member)
  refine ⟨route,inside, ?_⟩
  simp only [verifyRequires, Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq, List.all_eq_true]
  exact ⟨⟨positive, (mem _).mpr Arrives.start, fun h => good.2 ((mem _).mp h)⟩,
    fun e he => ⟨closed e he false,closed e he true⟩⟩

theorem violation_sound {rules : List Transition} {entry target : Nat} {route : List Nat}
    (ok : verifyViolation rules entry target route) : ¬ Requires rules entry target := by
  simp only [verifyViolation, beq_iff_eq] at ok
  exact fun good => good.2 (trace_sound Arrives.start ok)

theorem violation_complete {rules : List Transition} {entry target : Nat}
    (live : ∃ b, Arrives rules entry (target,b)) (bad : ¬ Requires rules entry target) :
    ∃ route, verifyViolation rules entry target route = true := by
  have failure : Arrives rules entry (target,false) := by
    obtain ⟨b,run⟩ := live
    cases b with
    | false => exact run
    | true => exact Classical.byContradiction (fun h => bad ⟨run,h⟩)
  obtain ⟨route,ok⟩ := trace_complete failure
  exact ⟨route, by simp [verifyViolation, ok]⟩

end Graaf
