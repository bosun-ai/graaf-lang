import Graaf.Relations

open Graaf Graaf.Relations

private def kinds := ["Directory", "File", "Symbol"]
private def rules : List Rule := [
  ⟨["Directory"], ["Directory", "File"]⟩,
  ⟨["File"], ["Symbol"]⟩,
  ⟨["File"], ["Symbol"]⟩,
  ⟨["Symbol"], ["Symbol"]⟩]

private def endpoints : List Char :=
  rules.flatMap fun rule => kinds.flatMap fun src => kinds.map fun dst =>
    let kind := fun i : Nat => if i = 0 then src else dst
    if accepts kind ⟨0, 1, rule⟩ then '+' else '-'

private def connections (mask : Nat) : List Connection :=
  (List.range 4).filterMap fun i => do
    let role ← match mask / (5 ^ i) % 5 with
      | 0 => none
      | 1 => some (Role.outcome "pass")
      | 2 => some (Role.outcome "reject")
      | 3 => some Role.route
      | _ => some Role.relation
    return ⟨i / 2, i % 2, role⟩

private def cell (mask : Nat) : Char :=
  match decideResult (events defaults (connections mask)) 0 1 0 "pass" with
  | .holds => '+'
  | .violation => '-'
  | .unreachable => '?'

def main : IO Unit := do
  IO.println (String.ofList endpoints)
  IO.println (String.ofList ((List.range 625).map cell))
