import Graaf.Decision

/-! Edges have already been resolved to vertex positions. The host fixes the kind
of each vertex and the permitted endpoints of each relationship. -/
namespace Graaf.Relations

structure Rule where
  sources : List String
  targets : List String

structure Link where
  src : Nat
  dst : Nat
  rule : Rule

def Compatible (kind : Nat → String) (edge : Link) : Prop :=
  (edge.rule.sources = [] ∨ kind edge.src ∈ edge.rule.sources) ∧
  (edge.rule.targets = [] ∨ kind edge.dst ∈ edge.rule.targets)

def accepts (kind : Nat → String) (edge : Link) : Bool :=
  (edge.rule.sources.isEmpty || edge.rule.sources.contains (kind edge.src)) &&
  (edge.rule.targets.isEmpty || edge.rule.targets.contains (kind edge.dst))

theorem accepts_iff (kind : Nat → String) (edge : Link) :
    accepts kind edge = true ↔ Compatible kind edge := by
  simp [accepts, Compatible]

theorem all_iff (kind : Nat → String) (edges : List Link) :
    edges.all (accepts kind) = true ↔ ∀ edge ∈ edges, Compatible kind edge := by
  simp [List.all_eq_true, accepts_iff]

/-- Results are the host's actual alternatives. A possible route with an
unknown result contributes [none]. A structural edge contributes no events. -/
inductive Role where
  | relation
  | route
  | outcome (name : String)

structure Connection where
  src : Nat
  dst : Nat
  role : Role

def executable (e : Connection) : Bool :=
  match e.role with
  | .relation => false
  | _ => true

def defaults (e : Connection) : List (Option String) :=
  match e.role with
  | .relation => []
  | .route => [none]
  | .outcome name => [some name]

def events (host : Connection → List (Option String)) (edges : List Connection) : List Event :=
  edges.flatMap fun edge =>
    if executable edge then (host edge).map (fun r => ⟨edge.src, edge.dst, r⟩) else []

/-- Even with parallel edges, removing every structural relationship preserves
the complete ordered event stream, for a fixed choice of results per edge. -/
theorem projection (host : Connection → List (Option String)) (edges : List Connection) :
    events host (edges.filter executable) = events host edges := by
  induction edges with
  | nil => rfl
  | cons edge edges ih =>
    cases h : executable edge <;> simp [events, h] at ih ⊢ <;> exact ih

theorem same_arrivals (host : Connection → List (Option String)) (edges : List Connection)
    (entry producer target : Nat) (last : Option String) :
    Latest (events host (edges.filter executable)) entry producer target last ↔
      Latest (events host edges) entry producer target last := by
  rw [projection]

theorem same_verdict (host : Connection → List (Option String)) (edges : List Connection)
    (entry target producer : Nat) (port : String) :
    decideResult (events host (edges.filter executable)) entry target producer port =
      decideResult (events host edges) entry target producer port := by
  rw [projection]

theorem projected_holds_iff (host : Connection → List (Option String)) (edges : List Connection)
    (entry target producer : Nat) (port : String) :
    decideResult (events host (edges.filter executable)) entry target producer port = .holds ↔
      RequiresResult (events host edges) entry target producer port := by
  rw [same_verdict, holds_iff]

end Graaf.Relations
