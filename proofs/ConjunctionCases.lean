import Graaf.Conjunction

/-!
# Two requirements on the same arrival

In `conjunctions.txt` every run starts at `a` (0) and the target is `ship`
(2). The possible moves, in order, are `a → b`, `a → ship`, `b → a` and
`b → ship`. Each move has two independent result bits. The two directions
between `a` and `b` let a later result replace an earlier one.

Each column asks for one result from `a` and one from `b`. A direct move
from `a` to `ship` reaches the target before `b` has produced any result,
so every column fails when this move is possible. See `tests/conjunctions.rs`.
-/

open Graaf

/-- Use 0 for authorized and 1 for denied in each pair of result bits. -/
private def port (i : Nat) := if i % 2 = 0 then "authorized" else "denied"

/-- Read each set bit as an event. Bits 0 to 3 leave `a`, and bits 4 to 7 leave `b`. -/
private def events (mask : Nat) : List Event :=
  (List.range 8).filterMap fun i =>
    if mask.testBit i then
      let src := i / 4
      let dst := if i / 2 % 2 = 0 then 1 - src else 2
      some ⟨src, dst, some (port i)⟩
    else none

/--
The high column bit selects the result for `a` and the low bit for `b`.
Write `+` if both hold on every arrival at a live target. The `-` cases
include unreachable targets because `decideAll` returns a Boolean.
-/
private def cell (graph : List Event) (i : Nat) : Char :=
  if decideAll graph 0 2 ⟨0, port (i / 2)⟩ [⟨1, port i⟩] then '+' else '-'

/-- Print four answers per event set, giving 1,024 decisions across 256 rows. -/
def main : IO Unit := do
  for mask in List.range 256 do
    IO.println (String.ofList ((List.range 4).map (cell (events mask))))
