/-! The input to expansion is a starting ID and a sequence of typed arrows.
Each arrow has its own annotation (kind, payload and metadata) and target. -/
namespace Graaf.Chain

variable {Id Annotation : Type}

def expand (start : Id) : List (Annotation × Id) → List (Id × Annotation × Id)
  | [] => []
  | (label, target) :: rest => (start, label, target) :: expand target rest

/-- Pair each arrow with the immediately preceding ID. -/
theorem neighbors (start : Id) (arrows : List (Annotation × Id)) :
    expand start arrows = (start :: arrows.map Prod.snd).zip arrows := by
  induction arrows generalizing start with
  | nil => rfl
  | cons arrow rest ih =>
    obtain ⟨label, target⟩ := arrow
    simp [expand, ih]

/-- Every annotation and target is recovered at its original position. -/
theorem recover (start : Id) (arrows : List (Annotation × Id)) :
    (expand start arrows).map Prod.snd = arrows := by
  induction arrows generalizing start with
  | nil => rfl
  | cons arrow rest ih =>
    obtain ⟨label, target⟩ := arrow
    simp [expand, ih]

theorem one_per_arrow (start : Id) (arrows : List (Annotation × Id)) :
    (expand start arrows).length = arrows.length := by
  simpa using congrArg List.length (recover start arrows)

/-- A formatter can split any chain at the last target of the first part. -/
theorem split (start : Id) (first second : List (Annotation × Id)) :
    expand start (first ++ second) =
      expand start first ++ expand (first.foldl (fun _ arrow => arrow.2) start) second := by
  induction first generalizing start with
  | nil => rfl
  | cons arrow rest ih =>
    obtain ⟨label, target⟩ := arrow
    simp [expand, ih]

end Graaf.Chain
