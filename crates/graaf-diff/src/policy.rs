use graaf_analysis::{Analysis, Claim, Verdict};
use graaf_schema::{GraphSchema, Node, Violation};
use serde::Serialize;

/// The same external claim is evaluated on both graphs, even after a rename.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Policy<'a> {
    pub claim: Claim<'a>,
    pub before: Status,
    pub after: Status,
}

impl Policy<'_> {
    /// A different witness alone does not change a verdict.
    #[must_use]
    pub fn changed(&self) -> bool {
        std::mem::discriminant(&self.before) != std::mem::discriminant(&self.after)
    }
}

/// Evidence for a lost guarantee uses the positions of that revision.
/// Only a proven status satisfies a mandatory policy.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Status {
    Proven,
    Counterexample {
        nodes: Vec<String>,
        edges: Vec<usize>,
        outcomes: Vec<Option<&'static str>>,
    },
    Unreachable,
    Unsupported {
        path: String,
        reason: String,
    },
    Invalid {
        path: String,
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
