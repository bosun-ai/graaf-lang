import Graaf.Difference

-- Every binary sequence with up to four positions, including repeated payloads.
private def sites : List (List Nat) :=
  (List.range 5).flatMap fun n =>
    (List.range (2^n)).map fun mask =>
      (List.range n).map fun i => (mask.testBit i).toNat

def main : IO Unit := do
  for before in sites do
    IO.println <| String.intercalate " " <| sites.map fun after =>
      let counts := Graaf.Difference.compare before after
      s!"{counts.removed}{counts.updated}{counts.added}"
