import Std

/-! Consider the payloads at one ordered endpoint pair with one schema key.
Each occurrence can be consumed only once, including identical sites. -/
namespace Graaf.Difference

variable {α : Type} [DecidableEq α]

def residual (xs : List α) : List α → List α
  | [] => xs
  | y :: ys => residual (xs.erase y) ys

theorem residual_count (x : α) (xs ys : List α) :
    (residual xs ys).count x = xs.count x - ys.count x := by
  induction ys generalizing xs with
  | nil => simp [residual]
  | cons y ys ih =>
    rw [residual, ih, List.count_erase, List.count_cons]
    omega

theorem no_equal_survivor (x : α) (xs ys : List α) :
    x ∈ residual xs ys → x ∉ residual ys xs := by
  rw [← List.count_eq_zero, residual_count]
  intro h
  have pos : (residual xs ys).count x ≠ 0 := fun z => List.count_eq_zero.mp z h
  rw [residual_count] at pos
  omega

theorem sum_preserved (xs ys : List α) :
    ((residual xs ys) ++ ys).Perm ((residual ys xs) ++ xs) := by
  rw [List.perm_iff_count]
  intro x
  rw [List.count_append, List.count_append, residual_count, residual_count]
  omega

/-- Pair remaining occurrences by position as updates. -/
structure Counts where
  removed : Nat
  updated : Nat
  added : Nat

def compare (xs ys : List α) : Counts :=
  let old := (residual xs ys).length
  let new := (residual ys xs).length
  ⟨old - new, min old new, new - old⟩

theorem deltas (xs ys : List α) :
    (compare xs ys).removed = xs.length - ys.length ∧
    (compare xs ys).added = ys.length - xs.length ∧
    (compare xs ys).removed + (compare xs ys).updated = (residual xs ys).length ∧
    (compare xs ys).added + (compare xs ys).updated = (residual ys xs).length := by
  have sizes := (sum_preserved xs ys).length_eq
  simp only [List.length_append] at sizes
  simp only [compare]
  omega

theorem unchanged_payloads_iff (xs ys : List α) :
    (compare xs ys).removed = 0 ∧ (compare xs ys).updated = 0 ∧ (compare xs ys).added = 0 ↔
    xs.Perm ys := by
  obtain ⟨_, _, l, r⟩ := deltas xs ys
  rw [List.perm_iff_count]
  constructor
  · intro h x
    have hl := List.count_le_length (a := x) (l := residual xs ys)
    have hr := List.count_le_length (a := x) (l := residual ys xs)
    rw [residual_count] at hl hr
    omega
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
