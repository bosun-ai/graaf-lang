import Graaf.Decision

/-!
# A passing route and a passing result are different questions

The first examples give explicit evidence for one fact. In `fallback`,
two transitions take the same route. One establishes the fact and the
other clears it. The second transition alone defeats the requirement.

The second group tracks the latest review result by name and checks the
same question with the decision procedure. In both groups a list of
numbers in `route` selects **positions** in the transition list.
-/

open Graaf
open Graaf.Effect

/-- A good result goes to vertex 1 and a bad one to vertex 2. -/
private def strict : List Transition := [⟨0,1,establish⟩, ⟨0,2,clear⟩]

/-- Both results can reach vertex 1. Only the first establishes the fact. -/
private def fallback : List Transition := [⟨0,1,establish⟩, ⟨0,1,clear⟩]

/-- The bad transition starts at vertex 7, which the entry cannot reach. -/
private def unused : List Transition := [⟨0,1,establish⟩, ⟨7,1,clear⟩]

/-- A closed set for `strict` and `unused`. For `unused` it safely includes an extra state. -/
private def covered := [(0,false),(1,true),(2,false)]

/-- A later step clears the fact. Preserving that value leaves it false at vertex 3. -/
private def stale : List Transition := [⟨0,1,establish⟩, ⟨1,2,clear⟩, ⟨2,3,keep⟩]

-- A route to `(1,true)` and a closed set excluding `(1,false)` prove the claim.
example : Requires strict 0 1 := requires_sound (route := [0]) (inside := covered) (by decide)
example : Requires unused 0 1 := requires_sound (route := [0]) (inside := covered) (by decide)
example : ¬ Requires fallback 0 1 := violation_sound (route := [1]) (by decide)
example : ¬ Requires stale 0 3 := violation_sound (route := [0,1,2]) (by decide)

-- Try to hide a failure, name an unreachable target, take the wrong route,
-- omit the entry, or submit a bad trace as evidence of a violation.
example : verifyRequires fallback 0 1 [0] covered = false := by decide
example : verifyRequires strict 0 9 [] covered = false := by decide
example : verifyRequires strict 0 1 [1] covered = false := by decide
example : verifyRequires strict 0 1 [0] [(1,true)] = false := by decide
example : verifyViolation strict 0 1 [1] = false := by decide
example : verifyViolation strict 0 1 [8] = false := by decide

/--
Review at 0 can pass to 1 or fail to 2. Vertex 1 can proceed to 3, while
2 can return to 0 for another review. The event named `done` comes from 1,
so it leaves the latest result from 0 alone.
-/
private def review : List Event :=
  [⟨0,1,some "pass"⟩, ⟨0,2,some "fail"⟩, ⟨1,3,some "done"⟩, ⟨2,0,none⟩]

-- Take positions 0 and 2. The latest review is still `pass` at 3.
example : RequiresResult review 0 3 0 "pass" :=
  (requires_iff_latest).mp (requires_sound (route := [0,2])
    (inside := [(0,false),(1,true),(2,false),(3,true)]) (by decide))

-- Add a shortcut after failure. Positions 1, 4 and 2 reach 3 without a new pass.
example : ¬ RequiresResult (review ++ [⟨2,1,none⟩]) 0 3 0 "pass" :=
  fun h => violation_sound (route := [1,4,2]) (by decide) (requires_iff_latest.mpr h)

-- An unknown result from the producer can also reach 3 through the usual next step.
example : ¬ RequiresResult (review ++ [⟨0,1,none⟩]) 0 3 0 "pass" :=
  fun h => violation_sound (route := [4,2]) (by decide) (requires_iff_latest.mpr h)

-- The search finds the answers without a supplied route or state set.
-- Vertex 7 is unreachable. At vertex 0 the initial arrival already lacks a pass.
example : decideResult review 0 3 0 "pass" = .holds := by decide
example : decideResult review 0 7 0 "pass" = .unreachable := by decide
example : decideResult (review ++ [⟨2,1,none⟩]) 0 3 0 "pass" = .violation := by decide
example : decideResult review 0 0 0 "pass" = .violation := by decide
