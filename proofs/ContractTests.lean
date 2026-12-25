import Graaf.Decision

open Graaf
open Graaf.Effect

-- A success-labelled edge may also be used after failure. The two
-- transitions share endpoints and have different effects on the fact.
private def strict : List Transition := [⟨0,1,establish⟩, ⟨0,2,clear⟩]
private def fallback : List Transition := [⟨0,1,establish⟩, ⟨0,1,clear⟩]
private def unused : List Transition := [⟨0,1,establish⟩, ⟨7,1,clear⟩]
private def covered := [(0,false),(1,true),(2,false)]
private def stale : List Transition := [⟨0,1,establish⟩, ⟨1,2,clear⟩, ⟨2,3,keep⟩]

example : Requires strict 0 1 := requires_sound (route := [0]) (inside := covered) (by decide)
example : Requires unused 0 1 := requires_sound (route := [0]) (inside := covered) (by decide)
example : ¬ Requires fallback 0 1 := violation_sound (route := [1]) (by decide)
example : ¬ Requires stale 0 3 := violation_sound (route := [0,1,2]) (by decide)
example : verifyRequires fallback 0 1 [0] covered = false := by decide
example : verifyRequires strict 0 9 [] covered = false := by decide
example : verifyRequires strict 0 1 [1] covered = false := by decide
example : verifyRequires strict 0 1 [0] [(1,true)] = false := by decide
example : verifyViolation strict 0 1 [1] = false := by decide
example : verifyViolation strict 0 1 [8] = false := by decide

-- The name on an incoming route need not be the latest result.
private def review : List Event :=
  [⟨0,1,some "pass"⟩, ⟨0,2,some "fail"⟩, ⟨1,3,some "done"⟩, ⟨2,0,none⟩]

example : RequiresResult review 0 3 0 "pass" :=
  (requires_iff_latest).mp (requires_sound (route := [0,2])
    (inside := [(0,false),(1,true),(2,false),(3,true)]) (by decide))

example : ¬ RequiresResult (review ++ [⟨2,1,none⟩]) 0 3 0 "pass" :=
  fun h => violation_sound (route := [1,4,2]) (by decide) (requires_iff_latest.mpr h)

example : ¬ RequiresResult (review ++ [⟨0,1,none⟩]) 0 3 0 "pass" :=
  fun h => violation_sound (route := [4,2]) (by decide) (requires_iff_latest.mpr h)

-- An executable decision with no extra search parameters.
example : decideResult review 0 3 0 "pass" = .holds := by decide
example : decideResult review 0 7 0 "pass" = .unreachable := by decide
example : decideResult (review ++ [⟨2,1,none⟩]) 0 3 0 "pass" = .violation := by decide
example : decideResult review 0 0 0 "pass" = .violation := by decide
