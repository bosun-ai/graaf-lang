import Std

/-!
# How do we count changes when payloads repeat?

Work within one group of parallel edges with the same ordered endpoints
and schema key. Compare old payloads `[A, A, B]` with new payloads `[A, C]`.
One `A` matches. The old side has `[A, B]` left and the new side has `[C]`.
One pair counts as an update and one old occurrence counts as a removal.

`residual_count` explains cancellation for one value. `deltas` accounts
for all occurrences. `unchanged_payloads_iff` says when all three counts
are zero. The choice of keys, which equal occurrence is displayed, and
whether the remaining edges were reordered are separate questions.
-/

namespace Graaf.Difference

variable {α : Type} [DecidableEq α]

/--
Start with `xs`. For each value in the second list, erase the first equal
occurrence still in `xs` if one exists. Unmatched requests have no effect.
-/
def residual (xs : List α) : List α → List α
  | [] => xs
  | y :: ys => residual (xs.erase y) ys

/--
For each value, the remaining count is its original count minus the number
of matches requested. Natural-number subtraction stops at zero.
-/
theorem residual_count (x : α) (xs ys : List α) :
    (residual xs ys).count x = xs.count x - ys.count x := by
  -- Each erasure changes `xs`, so the claim for the tail must work for any `xs`.
  induction ys generalizing xs with
  | nil => simp [residual]
  | cons y ys ih =>
    rw [residual, ih, List.count_erase, List.count_cons]
    omega

/--
A value remaining on the old side cannot also remain on the new side.
That would require each original count to be larger than the other.
-/
theorem no_equal_survivor (x : α) (xs ys : List α) :
    x ∈ residual xs ys → x ∉ residual ys xs := by
  rw [← List.count_eq_zero, residual_count]
  intro h
  have pos : (residual xs ys).count x ≠ 0 := fun z => List.count_eq_zero.mp z h
  rw [residual_count] at pos
  omega

/--
Adding each side's leftovers to the opposite original list gives the same
counts in both directions. Each value now occurs the larger of its two
original counts. `Perm` allows the resulting lists to differ in order.
-/
theorem sum_preserved (xs ys : List α) :
    ((residual xs ys) ++ ys).Perm ((residual ys xs) ++ xs) := by
  rw [List.perm_iff_count]
  intro x
  rw [List.count_append, List.count_append, residual_count, residual_count]
  omega

/-- Changes within a single group after all equal occurrences have been paired. -/
structure Counts where
  /-- Old occurrences left without a partner. -/
  removed : Nat
  /-- Pairs of remaining old and new occurrences with different payloads. -/
  updated : Nat
  /-- New occurrences left without a partner. -/
  added : Nat

/--
Use one update per pair of leftovers, up to the smaller remaining count.
Only the longer side can then have unpaired occurrences.
-/
def compare (xs ys : List α) : Counts :=
  let old := (residual xs ys).length
  let new := (residual ys xs).length
  ⟨old - new, min old new, new - old⟩

/--
The net length change gives the surplus additions or removals. Each
unmatched old occurrence is removed or updated, and each unmatched new
occurrence is added or updated. An update consumes one of each.
-/
theorem deltas (xs ys : List α) :
    (compare xs ys).removed = xs.length - ys.length ∧
    (compare xs ys).added = ys.length - xs.length ∧
    (compare xs ys).removed + (compare xs ys).updated = (residual xs ys).length ∧
    (compare xs ys).added + (compare xs ys).updated = (residual ys xs).length := by
  -- Equal totals after cancellation imply equal numbers of matches on both sides.
  have sizes := (sum_preserved xs ys).length_eq
  simp only [List.length_append] at sizes
  simp only [compare]
  omega

/--
All three counters are zero exactly when one list is a permutation of
the other. This includes duplicate counts. A reorder alone can therefore
have zero payload changes.
-/
theorem unchanged_payloads_iff (xs ys : List α) :
    (compare xs ys).removed = 0 ∧ (compare xs ys).updated = 0 ∧ (compare xs ys).added = 0 ↔
    xs.Perm ys := by
  obtain ⟨_, _, l, r⟩ := deltas xs ys
  rw [List.perm_iff_count]
  constructor
  -- With no changes, both leftovers have length zero. Compare the counts of any `x`.
  · intro h x
    have hl := List.count_le_length (a := x) (l := residual xs ys)
    have hr := List.count_le_length (a := x) (l := residual ys xs)
    rw [residual_count] at hl hr
    omega
  -- Conversely, equal counts leave no possible member in either residual list.
  · intro h
    have empty : ∀ a b : List α, (∀ x, a.count x = b.count x) → residual a b = [] := by
      intro a b eq
      apply List.eq_nil_iff_forall_not_mem.mpr
      intro x
      rw [← List.count_eq_zero, residual_count, eq x, Nat.sub_self]
    rw [empty xs ys h, List.length_nil] at l
    rw [empty ys xs (fun x => (h x).symm), List.length_nil] at r
    omega

end Graaf.Difference
