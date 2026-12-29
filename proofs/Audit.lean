import Lean
import Graaf.Analysis
import Graaf.Identity
import Graaf.Difference
import Graaf.Conjunction
import Graaf.Chain
import Graaf.Relations

open Lean in
run_cmd do
  let env ← getEnv
  let mut count : Nat := 0
  for (name, info) in env.constants do
    unless (`Graaf).isPrefixOf name do continue
    unless info.isTheorem do continue
    for ax in ← collectAxioms name do
      unless [`propext, `Classical.choice, `Quot.sound].contains ax do
        throwError "{name} relies on an extra axiom {ax}"
    count := count + 1
  if count == 0 then throwError "No Graaf proofs found"
  logInfo m!"Audited the axiom dependencies of {count} Graaf theorems."
