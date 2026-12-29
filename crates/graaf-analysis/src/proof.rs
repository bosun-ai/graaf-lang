use crate::{Analysis, Path};
use graaf_contracts::{Arrival, ArrivalStates, Hop};
use graaf_core::NodeIndex;
use graaf_schema::Segment;
use graaf_schema::Segment::{Field, Index};
use graaf_schema::{Edge, GraphSchema, Requirement, Violation};
use std::collections::HashMap;
use std::ops::Range;

/// A policy supplied by the caller, independent of the graph's declarations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Claim<'a> {
    /// Is there a path in the selection? A vertex reaches itself.
    Reachable { from: &'a str, to: &'a str },
    /// Is the target reachable and does every path visit the checkpoint?
    Checkpoint {
        from: &'a str,
        through: &'a str,
        to: &'a str,
    },
    /// Is the entire selected graph free of directed cycles?
    Acyclic,
    /// Is the target live, with this fact on every arrival from the entry?
    Arrival {
        at: &'a str,
        requires: &'a Requirement,
    },
}

/// A replayable witness in original connection order, including the actual
/// outcomes on each visit. Structural traces use an empty outcomes vector.
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Trace {
    pub path: Path,
    pub outcomes: Vec<Option<&'static str>>,
}

impl From<Path> for Trace {
    fn from(path: Path) -> Self {
        Self {
            path,
            outcomes: Vec::new(),
        }
    }
}

/// Data supporting a successful decision. Positions refer to this graph only.
#[derive(Debug, PartialEq, Eq)]
pub enum Evidence {
    Path(Path),
    /// A live path and the reachable set after deleting the checkpoint.
    Checkpoint {
        path: Path,
        without: Vec<NodeIndex>,
    },
    /// A topological order including isolated vertices.
    Order(Vec<NodeIndex>),
    /// A live trace and both reachable truth values at every vertex.
    Arrival {
        trace: Trace,
        states: Vec<ArrivalStates>,
    },
}

/// Only a proven claim satisfies a mandatory policy. A disconnected target
/// never establishes a universal claim by vacuity.
#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub enum Verdict {
    Proven(Evidence),
    Counterexample(Trace),
    Unreachable,
    Unsupported(Violation),
}

impl Path {
    /// Resolve every edge of this route against the original source map.
    ///
    /// # Errors
    /// Reports the first edge missing from the supplied map.
    pub fn edge_spans<G: GraphSchema>(
        &self,
        spans: &HashMap<String, Range<usize>, impl std::hash::BuildHasher>,
    ) -> Result<Vec<Range<usize>>, Violation> {
        self.edges
            .iter()
            .map(|edge| {
                let path = Segment::path(&[Field(G::SCHEMA.edges), Index(edge.index())]);
                spans
                    .get(&path)
                    .cloned()
                    .ok_or_else(|| Violation::at(path, "missing edge location"))
            })
            .collect()
    }
}

impl<G: GraphSchema> Analysis<'_, G> {
    /// Decide a caller's policy. Structural claims honor the view's selection.
    /// Arrival claims require the complete host model, including fallback edges.
    ///
    /// # Errors
    /// Returns an unknown reference or malformed host outcome table.
    pub fn prove(&self, claim: Claim<'_>) -> Result<Verdict, Violation> {
        Ok(match claim {
            Claim::Reachable { from, to } => self
                .shortest_path(self.node(from)?, self.node(to)?)
                .map_or(Verdict::Unreachable, |p| Verdict::Proven(Evidence::Path(p))),
            Claim::Checkpoint { from, through, to } => {
                let (start, via, target) = (self.node(from)?, self.node(through)?, self.node(to)?);
                let Some(path) = self.shortest_path(start, target) else {
                    return Ok(Verdict::Unreachable);
                };
                if let Some(bypass) = self.avoiding(start, target, Some(via)) {
                    Verdict::Counterexample(bypass.into())
                } else {
                    Verdict::Proven(Evidence::Checkpoint {
                        path,
                        without: self.reachable_avoiding(start, Some(via)),
                    })
                }
            }
            Claim::Acyclic => match self.topological_order() {
                Ok(order) => Verdict::Proven(Evidence::Order(order)),
                Err(cycle) => Verdict::Counterexample(cycle.witness.into()),
            },
            Claim::Arrival { at, requires } => self.arrival(at, requires)?,
        })
    }

    fn arrival(&self, at: &str, fact: &Requirement) -> Result<Verdict, Violation> {
        if self.selected.is_some() {
            return Ok(Verdict::Unsupported(Violation::at(
                Segment::path(&[Field(G::SCHEMA.edges)]),
                "arrival policies require the complete graph",
            )));
        }
        let graph = self.graph.graph();
        let node = |i: u32| self.graph.node_at(i as usize).expect("checked node");
        let dense = |i: usize| u32::try_from(i).expect("checked position");
        let lookup = |id: &str| self.ids().get(id).map(|p| dense(p.index()));
        let outgoing = |i| {
            self.graph
                .links_from(node(i))
                .iter()
                .map(|link| (dense(link.node.index()), dense(link.edge.index())))
        };
        let trace = |hops: Vec<Hop>| {
            let mut nodes = Vec::with_capacity(hops.len() + 1);
            let mut edges = Vec::with_capacity(hops.len());
            let mut outcomes = Vec::with_capacity(hops.len());
            nodes.push(self.ids()[graph.entry().expect("query has an entry")]);
            for (edge, outcome) in hops {
                let index = edge as usize;
                edges.push(self.graph.edge_indices().nth(index).expect("checked edge"));
                nodes.push(self.ids()[graph.edges()[index].target_id()]);
                outcomes.push(outcome);
            }
            Trace {
                path: Path { nodes, edges },
                outcomes,
            }
        };
        Ok(
            match graaf_contracts::query(graph, at, fact, lookup, outgoing)? {
                Arrival::Holds { route, states } => Verdict::Proven(Evidence::Arrival {
                    trace: trace(route),
                    states,
                }),
                Arrival::Violation(route) => Verdict::Counterexample(trace(route)),
                Arrival::Unreachable => Verdict::Unreachable,
                Arrival::Unsupported(reason) => Verdict::Unsupported(reason),
            },
        )
    }
}
