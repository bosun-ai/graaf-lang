import Graaf.Difference

/-!
# How changes to repeated payloads are encoded

Both axes of `differences.txt` use `sites`, so each row is an old payload
list and each column a new one. A cell gives three digits in the order
removed, updated, added. Changing `[0, 0]` to `[1]` pairs one update and
leaves one removal, giving `110`. See `tests/diff.rs`.
-/

/--
Enumerate the 31 binary lists of length zero through four, shortest first.
Within each length read each mask from the low bit up, so length two starts
`[0, 0]`, `[1, 0]`, `[0, 1]`, `[1, 1]`.
-/
private def sites : List (List Nat) :=
  (List.range 5).flatMap fun n =>
    (List.range (2^n)).map fun mask =>
      (List.range n).map fun i => (mask.testBit i).toNat

/-- Print the 961 comparisons. With at most four occurrences each count fits in one digit. -/
def main : IO Unit := do
  for before in sites do
    IO.println <| String.intercalate " " <| sites.map fun after =>
      let counts := Graaf.Difference.compare before after
      s!"{counts.removed}{counts.updated}{counts.added}"
