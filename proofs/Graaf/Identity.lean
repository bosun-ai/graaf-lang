import Std

/-! The host supplies a deterministic key. The equality used for the table
must agree with the host's decision about identical keys. -/
namespace Graaf.Identity

variable {Edge Key : Type} [DecidableEq Key]

/-- Process edges in order. Never insert an identity already seen. -/
def accepts (identity : Edge → Key) (seen : List Key) : List Edge → Bool
  | [] => true
  | e :: tail => if identity e ∈ seen then false else
      accepts identity (identity e :: seen) tail

theorem accepts_iff (identity : Edge → Key) (edges : List Edge) (seen : List Key) :
    accepts identity seen edges = true ↔
      (edges.map identity).Nodup ∧ ∀ k ∈ edges.map identity, k ∉ seen := by
  induction edges generalizing seen with
  | nil => simp [accepts]
  | cons e tail ih =>
    rw [accepts]
    split <;> simp only [List.map_cons, List.nodup_cons, List.mem_cons,
      ih, Bool.false_eq_true] <;> grind

theorem from_empty (identity : Edge → Key) (edges : List Edge) :
    accepts identity [] edges = true ↔ (edges.map identity).Nodup := by
  simp [accepts_iff]

/-- A key can refine endpoint equality, never identify reverse links with
different endpoints. The ordered-pair rule is the constant-key case. -/
def keyOf (ends : Edge → Nat × Nat) (key : Edge → Key) (e : Edge) :=
  (ends e, key e)

omit [DecidableEq Key] in
theorem same_key_iff (ends : Edge → Nat × Nat) (key : Edge → Key) (a b : Edge) :
    keyOf ends key a = keyOf ends key b ↔ ends a = ends b ∧ key a = key b := by
  simp [keyOf]

end Graaf.Identity
