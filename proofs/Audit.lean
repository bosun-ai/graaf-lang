import Lean
import Graaf.Analysis
import Graaf.Identity
import Graaf.Difference
import Graaf.Conjunction
import Graaf.Chain
import Graaf.Relations

/-!
# What assumptions did the proofs use?

Import the proof modules, then inspect the environment Lean built for them.
For each theorem under `Graaf`, `collectAxioms` follows its dependencies.
A new axiom or a proof gap such as `sorry` would fail the check, even if it
entered through a helper. The three permitted names below are Lean's standard
axioms for equality of equivalent propositions, choice and quotients.

The count includes theorems Lean generates. The documentation check applies
to public theorems with a source declaration. Lean's `linter.missingDocs`
checks definitions and types separately in `proofs/check`.
-/

-- `run_cmd` runs while Lean checks this file. A thrown error fails the proof job.
open Lean in
run_cmd do
  let env ← getEnv
  let mut count : Nat := 0
  for (name, info) in env.constants do
    unless (`Graaf).isPrefixOf name do continue
    unless info.isTheorem do continue
    -- Only source declarations have a range. Lean also creates helper
    -- theorems, for example the equations for a recursive definition.
    if (← findDeclarationRanges? name).isSome then
      let doc := (← findDocString? env name).getD ""
      if doc.trimAscii.isEmpty then throwError "Missing explanation for theorem {name}"
    for ax in ← collectAxioms name do
      unless [`propext, `Classical.choice, `Quot.sound].contains ax do
        throwError "{name} relies on an extra axiom {ax}"
    count := count + 1
  -- Guard against an empty audit, for example after changing the namespace.
  if count == 0 then throwError "No Graaf proofs found"
  logInfo m!"Audited the axiom dependencies of {count} Graaf theorems."
