import Std

/-!
# When do two edges count as duplicates?

The host picks a key for each edge. In a call graph, two calls from `a`
to `b` might count as one dependency or as two separate call sites.
`keyOf` keeps the ordered endpoints and lets the host add a site identifier.

`from_empty` is the result for a whole list. Its helper `accepts_iff` says
what must hold when some keys have already been processed. The proof uses
decidable equality on keys and assumes the host chooses a consistent key.
The Rust hash table must implement that same equality.
-/

namespace Graaf.Identity

variable {Edge Key : Type} [DecidableEq Key]

/--
Scan in order, rejecting any key seen before. `seen` holds the keys
reserved by the caller or by earlier steps of the scan.
-/
def accepts (identity : Edge → Key) (seen : List Key) : List Edge → Bool
  | [] => true
  | e :: tail => if identity e ∈ seen then false else
      accepts identity (identity e :: seen) tail

/--
A suffix passes exactly when its keys are distinct from each other and
absent from the initial `seen` list. Both conditions matter because the
recursive call adds the current key to `seen`.
-/
theorem accepts_iff (identity : Edge → Key) (edges : List Edge) (seen : List Key) :
    accepts identity seen edges = true ↔
      (edges.map identity).Nodup ∧ ∀ k ∈ edges.map identity, k ∉ seen := by
  -- Keep the induction hypothesis available for the larger set of seen keys.
  induction edges generalizing seen with
  | nil => simp [accepts]
  | cons e tail ih =>
    rw [accepts]
    split <;> simp only [List.map_cons, List.nodup_cons, List.mem_cons,
      ih, Bool.false_eq_true] <;> grind

/-- Starting with no reserved keys, success means every projected key is distinct. -/
theorem from_empty (identity : Edge → Key) (edges : List Edge) :
    accepts identity [] edges = true ↔ (edges.map identity).Nodup := by
  simp [accepts_iff]

/--
Use the ordered endpoints together with the host's key. A constant host
key gives the rule that permits only one edge per ordered pair.
-/
def keyOf (ends : Edge → Nat × Nat) (key : Edge → Key) (e : Edge) :=
  (ends e, key e)

omit [DecidableEq Key] in
/--
Two such identities agree exactly when both the ordered endpoints and
the host keys agree. Reversing an edge with distinct endpoints changes its key.
-/
theorem same_key_iff (ends : Edge → Nat × Nat) (key : Edge → Key) (a b : Edge) :
    keyOf ends key a = keyOf ends key b ↔ ends a = ends b ∧ key a = key b := by
  simp [keyOf]

end Graaf.Identity
