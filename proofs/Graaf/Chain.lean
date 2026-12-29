/-!
# What does a chain of arrows mean?

Read `a -calls-> b -reads-> c` as two edges. The first ends at `b`, so the
second starts there. The second keeps its own label. There is no edge from
`a` to `c` unless the author adds one.

We start after parsing. `Id` can be any node identifier and `Annotation` can
include a kind, payload and source location. The proofs never look inside
either type. Read `neighbors` for the sources, `recover` for the rest of each
edge and `split` for what a formatter can safely do.
-/

namespace Graaf.Chain

variable {Id Annotation : Type}

/--
Turn each `(annotation, target)` into `(source, annotation, target)`.
Pass the current target to the next call as its source.
-/
def expand (start : Id) : List (Annotation × Id) → List (Id × Annotation × Id)
  | [] => []
  | (label, target) :: rest => (start, label, target) :: expand target rest

/--
The sources are the start followed by the previous targets.
`zip` stops when the arrows run out, leaving the last target unused as a source.
-/
theorem neighbors (start : Id) (arrows : List (Annotation × Id)) :
    expand start arrows = (start :: arrows.map Prod.snd).zip arrows := by
  -- The tail starts at a different node. `generalizing start` lets us
  -- use the induction hypothesis (`ih`) with that new starting point.
  induction arrows generalizing start with
  | nil => rfl
  | cons arrow rest ih =>
    obtain ⟨label, target⟩ := arrow
    simp [expand, ih]

/--
Dropping the sources recovers the original arrows in order, even with repeats.
Lean reads each triple as `(source, (annotation, target))`, so `Prod.snd`
keeps both the annotation and the target.
-/
theorem recover (start : Id) (arrows : List (Annotation × Id)) :
    (expand start arrows).map Prod.snd = arrows := by
  induction arrows generalizing start with
  | nil => rfl
  | cons arrow rest ih =>
    obtain ⟨label, target⟩ := arrow
    simp [expand, ih]

/-- Each arrow contributes exactly one edge. Take the lengths of both lists in `recover`. -/
theorem one_per_arrow (start : Id) (arrows : List (Annotation × Id)) :
    (expand start arrows).length = arrows.length := by
  simpa using congrArg List.length (recover start arrows)

/--
Splitting a chain at a shared node preserves the entire ordered edge list.
The fold remembers the last target of `first`, or `start` if `first` is empty.
-/
theorem split (start : Id) (first second : List (Annotation × Id)) :
    expand start (first ++ second) =
      expand start first ++ expand (first.foldl (fun _ arrow => arrow.2) start) second := by
  induction first generalizing start with
  | nil => rfl
  | cons arrow rest ih =>
    obtain ⟨label, target⟩ := arrow
    simp [expand, ih]

end Graaf.Chain
