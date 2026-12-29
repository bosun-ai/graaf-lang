import Graaf.Relations

/-!
# Two different questions about relationships

`relations.txt` has two rows. The first asks which source and target kinds
a schema accepts. The second asks whether the execution events guarantee
a result. The Rust consumers are `tests/edge_kinds.rs` and `tests/execution.rs`
respectively. Keep the order of the cases in sync with those readers.
-/

open Graaf Graaf.Relations

/-- Source and target kinds in the order used to enumerate each rule. -/
private def kinds := ["Directory", "File", "Symbol"]

/--
The rules for `contains`, `declares`, `references` and `uses`, in that order.
The two middle rules both connect a file to a symbol.
-/
private def rules : List Rule := [
  ⟨["Directory"], ["Directory", "File"]⟩,
  ⟨["File"], ["Symbol"]⟩,
  ⟨["File"], ["Symbol"]⟩,
  ⟨["Symbol"], ["Symbol"]⟩]

/-- Emit nine answers per rule, varying the target fastest. `+` means allowed. -/
private def endpoints : List Char :=
  rules.flatMap fun rule => kinds.flatMap fun src => kinds.map fun dst =>
    let kind := fun i : Nat => if i = 0 then src else dst
    if accepts kind ⟨0, 1, rule⟩ then '+' else '-'

/--
Read four base-five digits, least significant first, for `0 → 0`, `0 → 1`,
`1 → 0` and `1 → 1`. The five choices are absent, pass, reject, a route
with an unknown result, or a structural link.
-/
private def connections (mask : Nat) : List Connection :=
  (List.range 4).filterMap fun i => do
    let role ← match mask / (5 ^ i) % 5 with
      | 0 => none
      | 1 => some (Role.outcome "pass")
      | 2 => some (Role.outcome "reject")
      | 3 => some Role.route
      | _ => some Role.relation
    return ⟨i / 2, i % 2, role⟩

/--
Start at producer 0 and require its latest result to be pass at vertex 1.
With the default outcomes a structural link alone gives `?` (unreachable).
An unknown-result route from 0 to 1 gives `-` (violation). A pass on that
route gives `+` (satisfied).
-/
private def cell (mask : Nat) : Char :=
  match decideResult (events defaults (connections mask)) 0 1 0 "pass" with
  | .holds => '+'
  | .violation => '-'
  | .unreachable => '?'

/-- Print 36 endpoint checks followed by a row for all `5^4 = 625` graphs. -/
def main : IO Unit := do
  IO.println (String.ofList endpoints)
  IO.println (String.ofList ((List.range 625).map cell))
