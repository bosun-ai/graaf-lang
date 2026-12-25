import Graaf.Decision

/-! Each row describes a subset of the eight possible labelled edges.
Bit 4·source + 2·destination + result selects an edge. Column
8·entry + 4·producer + 2·target + port selects a requirement. -/
open Graaf

private def result (i : Nat) := if i % 2 = 0 then "pass" else "fail"

private def events (mask : Nat) : List Event :=
  (List.range 8).filterMap fun i =>
    if mask.testBit i then some ⟨i / 4, i / 2 % 2, some (result i)⟩ else none

private def cell (graph : List Event) (i : Nat) : Char :=
  match decideResult graph (i / 8) (i / 2 % 2) (i / 4 % 2) (result i) with
  | .holds => '+'
  | .violation => '-'
  | .unreachable => '?'

def main : IO Unit := do
  for mask in List.range 256 do
    IO.println (String.ofList ((List.range 16).map (cell (events mask))))
