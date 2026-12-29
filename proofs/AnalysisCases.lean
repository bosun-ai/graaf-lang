import Graaf.Analysis

/-!
# Structural queries for every three-vertex graph with at most one edge per pair

Row `mask` in `analysis.txt` describes one graph. The nine cells run from
`(0,0)` to `(2,2)` in source order, then target order. Each cell has four
digits. The last digit of the row records whether the graph has a cycle.

In the empty graph the cell for `(0,0)` is `0111`. The zero-step path has
distance 0, is the only simple path, gives mutual reachability and visits
vertex 0. For `(0,1)` the cell is `9000`. See `tests/analysis.rs`.
-/

open Graaf Graaf.Analysis

/-- Bit `3 * source + target` selects a directed edge, including a possible self-loop. -/
private def graph (mask : Nat) : Graph :=
  ⟨3, (List.range 9).filterMap fun i =>
    if mask.testBit i then some ⟨i / 3, i % 3, false⟩ else none⟩

/--
Encode shortest distance (9 for unreachable), simple path count, mutual
reachability (0 or 1) and a checkpoint mask. Bit `u` requires at least one
path and a visit to `u` on every path. Endpoints count as visits.
-/
private def cell (g : Graph) (s t : Nat) : String :=
  let routes := paths g s t g.size
  let distance := routes.foldl (fun d vs => min d (vs.length - 1)) 9
  let same := !routes.isEmpty && !(paths g t s g.size).isEmpty
  let gates := (List.range g.size).foldl (fun mask u =>
    if !routes.isEmpty && routes.all (·.contains u) then mask + 2^u else mask) 0
  s!"{distance}{routes.length}{same.toNat}{gates}"

/-- Print all 512 rows, with 36 digits for the ordered pairs and one for cycles. -/
def main : IO Unit := do
  for mask in List.range 512 do
    let g := graph mask
    let answers := (List.range 9).map fun i => cell g (i/3) (i%3)
    -- A cycle consists of one edge and a path back. A self-loop needs zero steps back.
    let hasCycle := g.edges.any fun e => !(paths g e.dst e.src g.size).isEmpty
    IO.println (String.join answers ++ toString hasCycle.toNat)
