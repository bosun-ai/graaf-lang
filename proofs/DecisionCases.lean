import Graaf.Decision

/-!
# A table of single-result verdicts

`decisions.txt` covers all subsets of eight possible events on two vertices.
Read row and column numbers from zero. Row 4 selects only bit 2, the pass
from 0 to 1. Column 2 asks for a pass from producer 0 on arrival at 1
starting at 0. That cell is `+`. Column 3 requires a failure instead, so
its cell is `-`. See `tests/requirements.rs` for the Rust side.
-/

open Graaf

/-- The low bit selects the result, with 0 for pass and 1 for fail. -/
private def result (i : Nat) := if i % 2 = 0 then "pass" else "fail"

/--
Bit `4 * source + 2 * destination + result` selects one event. Both results
can occur between the same endpoints, and loops are allowed.
-/
private def events (mask : Nat) : List Event :=
  (List.range 8).filterMap fun i =>
    if mask.testBit i then some ⟨i / 4, i / 2 % 2, some (result i)⟩ else none

/--
Column `8 * entry + 4 * producer + 2 * target + port` names a requirement.
Write `+` for satisfied, `-` for a failing arrival and `?` for unreachable.
-/
private def cell (graph : List Event) (i : Nat) : Char :=
  match decideResult graph (i / 8) (i / 2 % 2) (i / 4 % 2) (result i) with
  | .holds => '+'
  | .violation => '-'
  | .unreachable => '?'

/-- Print 256 event sets with 16 questions each, giving 4,096 verdicts. -/
def main : IO Unit := do
  for mask in List.range 256 do
    IO.println (String.ofList ((List.range 16).map (cell (events mask))))
