use crate::{Analysis, Path};
use graaf_contracts::{Arrival, ArrivalStates, Hop};
use graaf_core::NodeIndex;
use graaf_schema::Segment;
use graaf_schema::Segment::{Field, Index};
use graaf_schema::{Edge, GraphSchema, Requirement, Violation};
use std::collections::HashMap;
use std::ops::Range;

/// A policy supplied to [`Analysis::prove`], independent of the document.
///
/// A checkpoint requires a visit. An arrival claim also cares about the
/// producer’s latest result, which can change on a retry.
///
/// # Examples
///
/// ```
/// use graaf::Requirement;
/// use graaf_analysis::Claim;
///
/// let pass = Requirement::new("review", "pass")?;
/// let arrival = Claim::Arrival { at: "publish", requires: &pass };
///
/// // A checkpoint asks only whether the path passes through review.
/// let checkpoint = Claim::Checkpoint { from: "start", through: "review", to: "publish" };
/// # let _ = (arrival, checkpoint);
/// # Ok::<(), graaf::Violation>(())
/// ```
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schemars",
    schemars(
        description = "A policy supplied to `prove`, independent of the document.\n\n\
            A checkpoint requires a visit. An arrival claim also cares about the \
            producer’s latest result, which can change on a retry."
    )
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Claim<'a> {
    /// Is there a path in the selection? A vertex reaches itself.
    Reachable {
        /// Starting node ID.
        from: &'a str,
        /// Node ID to reach.
        to: &'a str,
    },
    /// Is the target reachable and does every path visit the checkpoint?
    Checkpoint {
        /// Starting node ID.
        from: &'a str,
        /// ID of the node that every path must visit.
        through: &'a str,
        /// Target node ID. At least one path must reach it.
        to: &'a str,
    },
    /// Is the entire selected graph free of directed cycles?
    Acyclic,
    /// Is the target live, with this fact on every arrival from the entry?
    Arrival {
        /// ID of the node whose incoming paths are checked.
        at: &'a str,
        /// Result that must hold each time the target is reached.
        requires: &'a Requirement,
    },
}

/// A recorded walk that can explain a decision.
///
/// Each position refers to the original graph. A retry can visit a node
/// more than once with a different result.
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Trace {
    /// Node and edge positions in traversal order.
    pub path: Path,
    /// Result for each step of an arrival trace, with `None` for an unknown
    /// result. Structural queries leave this vector empty.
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
    /// A shortest path from the requested source to its target.
    Path(Path),
    /// A live path and the reachable set after deleting the checkpoint.
    Checkpoint {
        /// A path that shows the target is reachable.
        path: Path,
        /// Nodes still reachable when the checkpoint is excluded.
        without: Vec<NodeIndex>,
    },
    /// A topological order including isolated vertices.
    Order(Vec<NodeIndex>),
    /// A live trace and both reachable truth values at every vertex.
    Arrival {
        /// One arrival where the required fact holds.
        trace: Trace,
        /// Possible truth values of the fact at each node, in node order.
        states: Vec<ArrivalStates>,
    },
}

/// Only a proven claim satisfies a mandatory policy. A disconnected target
/// never establishes a universal claim by vacuity.
#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub enum Verdict {
    /// The graph satisfies the claim. Inspect the evidence to see why.
    Proven(Evidence),
    /// A path, cycle or sequence of outcomes that breaks the claim.
    Counterexample(Trace),
    /// The target cannot be reached, so there is no successful witness.
    Unreachable,
    /// The available graph or host model cannot decide the claim.
    Unsupported(Violation),
}

impl Path {
    /// Locate each arrow of this path in the original document.
    ///
    /// Use the source map from the same revision and the schema used to
    /// read it. Ranges are UTF-8 byte offsets in traversal order.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{GraphSchema, SourceMap, Violation};
    /// use graaf_analysis::Path;
    ///
    /// fn arrows<'a, G: GraphSchema>(
    ///     path: &Path,
    ///     text: &'a str,
    ///     map: &SourceMap,
    /// ) -> Result<Vec<&'a str>, Violation> {
    ///     let ranges = path.edge_spans::<G>(map)?;
    ///     Ok(ranges.into_iter().map(|range| &text[range]).collect())
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Return the first edge path missing from the source map.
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
    /// Decide a claim and return evidence or an explanation.
    ///
    /// Structural claims use the selected edges. Arrival claims require the
    /// complete graph so no fallback is omitted. Treat only [`Verdict::Proven`]
    /// as success. A well-formed query can return [`Verdict::Unsupported`],
    /// for example when an arrival check is run on a filtered view.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{GraphSchema, Violation};
    /// use graaf_analysis::{Analysis, Claim, Verdict};
    ///
    /// fn can_ship<G: GraphSchema>(view: &Analysis<G>) -> Result<bool, Violation> {
    ///     let claim = Claim::Checkpoint { from: "start", through: "review", to: "ship" };
    ///     Ok(matches!(view.prove(claim)?, Verdict::Proven(_)))
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Return a [`Violation`] for unknown references or malformed host
    /// outcome data.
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
