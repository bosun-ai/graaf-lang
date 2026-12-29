use crate::queries::{Path, View};
use graaf::{Claim, GraphSchema, Requirement};
use serde::{Deserialize, Serialize};

/// A question about the selected graph. Only a proven verdict satisfies a required policy.
#[derive(Deserialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum PolicyClaim {
    /// Does any path connect these nodes?
    Reachable { from: String, to: String },
    /// Can the target be reached, and must every path visit this checkpoint?
    Checkpoint {
        from: String,
        through: String,
        to: String,
    },
    /// Is the graph free of directed cycles?
    Acyclic,
    /// Does every arrival carry the producer's latest required result?
    Arrival { at: String, requires: Requirement },
}

impl PolicyClaim {
    pub fn borrow(&self) -> Claim<'_> {
        match self {
            Self::Reachable { from, to } => Claim::Reachable { from, to },
            Self::Checkpoint { from, through, to } => Claim::Checkpoint { from, through, to },
            Self::Acyclic => Claim::Acyclic,
            Self::Arrival { at, requires } => Claim::Arrival { at, requires },
        }
    }
}

/// A walk and the result of each transition. Structural paths have no outcomes.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
pub(crate) struct Trace<'a> {
    path: Path<'a>,
    outcomes: Vec<Option<&'static str>>,
}

/// Which fact states can reach a node in declaration order.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
pub(crate) struct ArrivalStates {
    absent: bool,
    present: bool,
}

/// Evidence supporting a particular proven claim.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Evidence<'a> {
    Path {
        path: Path<'a>,
    },
    Checkpoint {
        path: Path<'a>,
        without: Vec<&'a str>,
    },
    Order {
        order: Vec<&'a str>,
    },
    Arrival {
        trace: Trace<'a>,
        states: Vec<ArrivalStates>,
    },
}

/// A policy decision with evidence, a failing trace or the reason no proof was possible.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum Verdict<'a> {
    Proven { evidence: Evidence<'a> },
    Counterexample { trace: Trace<'a> },
    Unreachable,
    Unsupported { path: String, reason: String },
}

impl<'g, G: GraphSchema> View<'g, G> {
    fn trace(&self, trace: graaf::Trace) -> Trace<'g> {
        Trace {
            path: self.path(&trace.path),
            outcomes: trace.outcomes,
        }
    }

    pub fn prove(&self, claim: &PolicyClaim) -> Result<Verdict<'g>, graaf::Violation> {
        Ok(match self.analysis.prove(claim.borrow())? {
            graaf::Verdict::Proven(proof) => Verdict::Proven {
                evidence: match proof {
                    graaf::Evidence::Path(path) => Evidence::Path {
                        path: self.path(&path),
                    },
                    graaf::Evidence::Checkpoint { path, without } => Evidence::Checkpoint {
                        path: self.path(&path),
                        without: self.ids(&without),
                    },
                    graaf::Evidence::Order(nodes) => Evidence::Order {
                        order: self.ids(&nodes),
                    },
                    graaf::Evidence::Arrival { trace, states } => Evidence::Arrival {
                        trace: self.trace(trace),
                        states: states
                            .into_iter()
                            .map(|s| ArrivalStates {
                                absent: s.absent,
                                present: s.present,
                            })
                            .collect(),
                    },
                },
            },
            graaf::Verdict::Counterexample(trace) => Verdict::Counterexample {
                trace: self.trace(trace),
            },
            graaf::Verdict::Unreachable => Verdict::Unreachable,
            graaf::Verdict::Unsupported(reason) => Verdict::Unsupported {
                path: reason.path,
                reason: reason.message,
            },
        })
    }
}
