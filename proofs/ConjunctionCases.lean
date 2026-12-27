import Graaf.Conjunction

/-! Edges in order are a → b, a → ship, b → a and b → ship.
Each pair of bits enables either or both results. Columns select one required
outcome from a and one from b. Entry is a and the target is ship. -/
open Graaf

private def port (i : Nat) := if i % 2 = 0 then "authorized" else "denied"

private def events (mask : Nat) : List Event :=
  (List.range 8).filterMap fun i =>
    if mask.testBit i then
      let src := i / 4
      let dst := if i / 2 % 2 = 0 then 1 - src else 2
      some ⟨src, dst, some (port i)⟩
    else none

private def cell (graph : List Event) (i : Nat) : Char :=
  if decideAll graph 0 2 ⟨0, port (i / 2)⟩ [⟨1, port i⟩] then '+' else '-'

def main : IO Unit := do
  for mask in List.range 256 do
    IO.println (String.ofList ((List.range 4).map (cell (events mask))))
