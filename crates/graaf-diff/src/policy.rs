use graaf_analysis::{Analysis, Claim, Verdict};
use graaf_schema::{GraphSchema, Node, Violation};
use serde::Serialize;

/// The same external claim is evaluated on both graphs, even after a rename.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Policy<'a> {
    /// The caller’s claim, using its original node IDs in both graphs.
    pub claim: Claim<'a>,
    /// Result in the earlier revision.
    pub before: Status,
    /// Result in the later revision.
    pub after: Status,
}

impl Policy<'_> {
    /// Return whether the [`Status`] variant differs between revisions.
    ///
    /// Two counterexamples can follow different paths and still have the
    /// same status. Check [`Self::after`] for [`Status::Proven`] to enforce
    /// a policy.
    #[must_use]
    pub fn changed(&self) -> bool {
        std::mem::discriminant(&self.before) != std::mem::discriminant(&self.after)
    }
}

/// Evidence for a lost guarantee uses the positions of that revision.
/// Only a proven status satisfies a mandatory policy.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Status {
    /// The claim holds in this revision.
    Proven,
    /// A path, cycle or arrival that breaks the claim.
    Counterexample {
        /// Node IDs in traversal order, including repeated visits.
        nodes: Vec<String>,
        /// Edge positions in this revision, in traversal order.
        edges: Vec<usize>,
        /// Actual result for each step of an arrival trace. Empty for structural claims.
        outcomes: Vec<Option<&'static str>>,
    },
    /// The requested target cannot be reached.
    Unreachable,
    /// The host model cannot decide the claim.
    Unsupported {
        /// Field path associated with the limitation.
        path: String,
        /// Why the host cannot decide the claim.
        reason: String,
    },
    /// The claim refers to an unknown node or invalid outcome data.
    Invalid {
        /// Path of the invalid reference or data.
        path: String,
        /// Why the query could not run.
        reason: String,
    },
}

impl Status {
    pub(crate) fn of<G: GraphSchema>(graph: &G, view: &Analysis<'_, G>, claim: Claim<'_>) -> Self {
        match view.prove(claim) {
            Ok(Verdict::Proven(_)) => Self::Proven,
            Ok(Verdict::Counterexample(trace)) => Self::Counterexample {
                nodes: trace
                    .path
                    .nodes()
                    .iter()
                    .map(|pos| graph.nodes()[pos.index()].id().to_owned())
                    .collect(),
                edges: trace.path.edges().iter().map(|pos| pos.index()).collect(),
                outcomes: trace.outcomes,
            },
            Ok(Verdict::Unreachable) => Self::Unreachable,
            Ok(Verdict::Unsupported(Violation { path, message, .. })) => Self::Unsupported {
                path,
                reason: message,
            },
            Err(Violation { path, message, .. }) => Self::Invalid {
                path,
                reason: message,
            },
        }
    }
}
