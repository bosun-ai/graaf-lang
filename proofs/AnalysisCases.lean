import Graaf.Analysis
open Graaf Graaf.Analysis

private def graph (mask : Nat) : Graph :=
  ⟨3, (List.range 9).filterMap fun i =>
    if mask.testBit i then some ⟨i / 3, i % 3, false⟩ else none⟩

private def cell (g : Graph) (s t : Nat) : String :=
  let routes := paths g s t g.size
  let distance := routes.foldl (fun d vs => min d (vs.length - 1)) 9
  let same := !routes.isEmpty && !(paths g t s g.size).isEmpty
  let gates := (List.range g.size).foldl (fun mask u =>
    if !routes.isEmpty && routes.all (·.contains u) then mask + 2^u else mask) 0
  s!"{distance}{routes.length}{same.toNat}{gates}"

def main : IO Unit := do
  for mask in List.range 512 do
    let g := graph mask
    let answers := (List.range 9).map fun i => cell g (i/3) (i%3)
    let hasCycle := g.edges.any fun e => !(paths g e.dst e.src g.size).isEmpty
    IO.println (String.join answers ++ toString hasCycle.toNat)
