import Graaf.Decision

/-!
# Which connections can exist, and which can run?

An edge from a file to a symbol can be a valid reference without authorizing
a step from one to the other. We ask two questions separately.

* `accepts_iff` and `all_iff` check endpoint kinds. For example, a declaration
  can require a file at its source and a symbol at its target.
* `projection` shows that removing structural edges preserves the full list
  of execution events. The results that follow reuse this equality.

Node IDs and kinds have already been resolved. Both sides of `projection`
use the same host function for the possible results of each connection.
Removing a structural edge can still change ordinary graph reachability.
-/

namespace Graaf.Relations

/-- The node kinds permitted at each end of one relationship. -/
structure Rule where
  /-- Allowed kinds for the source, or `[]` for any kind. -/
  sources : List String
  /-- Allowed kinds for the target, or `[]` for any kind. -/
  targets : List String

/-- A directed edge paired with the schema rule chosen for its kind. -/
structure Link where
  /-- Position of the source node. -/
  src : Nat
  /-- Position of the target node. -/
  dst : Nat
  /-- Restrictions on these two endpoints. -/
  rule : Rule

/--
Both endpoints meet their restrictions. An empty list leaves that end
unrestricted, independently of the other end.
-/
def Compatible (kind : Nat → String) (edge : Link) : Prop :=
  (edge.rule.sources = [] ∨ kind edge.src ∈ edge.rule.sources) ∧
  (edge.rule.targets = [] ∨ kind edge.dst ∈ edge.rule.targets)

/-- Check both kinds using Boolean list operations. -/
def accepts (kind : Nat → String) (edge : Link) : Bool :=
  (edge.rule.sources.isEmpty || edge.rule.sources.contains (kind edge.src)) &&
  (edge.rule.targets.isEmpty || edge.rule.targets.contains (kind edge.dst))

/-- The Boolean check accepts exactly the links that satisfy `Compatible`. -/
theorem accepts_iff (kind : Nat → String) (edge : Link) :
    accepts kind edge = true ↔ Compatible kind edge := by
  simp [accepts, Compatible]

/-- Checking the entire list succeeds precisely when each link satisfies its own rule. -/
theorem all_iff (kind : Nat → String) (edges : List Link) :
    edges.all (accepts kind) = true ↔ ∀ edge ∈ edges, Compatible kind edge := by
  simp [List.all_eq_true, accepts_iff]

/-- The meaning the schema assigns to a connection for execution. -/
inductive Role where
  /-- A structural link, such as a file reference. It generates no events. -/
  | relation
  /-- A possible move whose result is unknown by default. -/
  | route
  /-- A possible move with a named default result. -/
  | outcome (name : String)

/-- One resolved connection and its role in the execution model. -/
structure Connection where
  /-- Vertex the connection leaves. -/
  src : Nat
  /-- Vertex the connection enters. -/
  dst : Nat
  /-- Determines whether this connection can contribute any events. -/
  role : Role

/-- Select routes and outcomes as possible sources of execution events. -/
def executable (e : Connection) : Bool :=
  match e.role with
  | .relation => false
  | _ => true

/--
Use the role's usual alternatives. The empty list means no event can
occur. The list `[none]` means a move is possible with an unknown result.
-/
def defaults (e : Connection) : List (Option String) :=
  match e.role with
  | .relation => []
  | .route => [none]
  | .outcome name => [some name]

/--
Take executable connections in order and emit one event per alternative
supplied by the host. A host can allow several results on the same route.
-/
def events (host : Connection → List (Option String)) (edges : List Connection) : List Event :=
  edges.flatMap fun edge =>
    if executable edge then (host edge).map (fun r => ⟨edge.src, edge.dst, r⟩) else []

/--
For a fixed host, removing structural connections preserves the ordered
event list exactly, including repeats. Each structural connection contributes
an empty list, and each executable one contributes the same events either way.
-/
theorem projection (host : Connection → List (Option String)) (edges : List Connection) :
    events host (edges.filter executable) = events host edges := by
  induction edges with
  | nil => rfl
  | cons edge edges ih =>
    -- Split on the first role. In both cases only the tail equality remains.
    cases h : executable edge <;> simp [events, h] at ih ⊢ <;> exact ih

/-- The same latest results are possible at the target after filtering. -/
theorem same_arrivals (host : Connection → List (Option String)) (edges : List Connection)
    (entry producer target : Nat) (last : Option String) :
    Latest (events host (edges.filter executable)) entry producer target last ↔
      Latest (events host edges) entry producer target last := by
  rw [projection]

/-- The verdict for a given result depends only on the preserved event list. -/
theorem same_verdict (host : Connection → List (Option String)) (edges : List Connection)
    (entry target producer : Nat) (port : String) :
    decideResult (events host (edges.filter executable)) entry target producer port =
      decideResult (events host edges) entry target producer port := by
  rw [projection]

/--
Success on the filtered graph means exactly that the requested result
holds on every arrival at a live target in the original event model.
-/
theorem projected_holds_iff (host : Connection → List (Option String)) (edges : List Connection)
    (entry target producer : Nat) (port : String) :
    decideResult (events host (edges.filter executable)) entry target producer port = .holds ↔
      RequiresResult (events host edges) entry target producer port := by
  rw [same_verdict, holds_iff]

end Graaf.Relations
