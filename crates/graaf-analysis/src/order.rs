use crate::{Analysis, Path};
use graaf_core::{EdgeIndex, Link, NodeIndex};
use graaf_schema::Segment;
use graaf_schema::Segment::{Field, Index};
use graaf_schema::{Edge, GraphSchema};

/// A topological order is impossible. The last edge returns to an active ancestor.
#[derive(Debug, thiserror::Error)]
#[error("{path}: cycle in selected graph")]
pub struct Cycle {
    /// Serialized field path of the target that closes the cycle.
    pub path: String,
    pub(crate) witness: Path,
}
impl Cycle {
    /// Borrow the closed walk. Its last node is the same as its first.
    #[must_use]
    pub const fn witness(&self) -> &Path {
        &self.witness
    }
}

struct Frame {
    node: NodeIndex,
    cursor: usize,
    via: Option<EdgeIndex>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Visit {
    New,
    Active,
    Done,
}

impl<G: GraphSchema> Analysis<'_, G> {
    /// List edges to active ancestors during a depth-first traversal.
    ///
    /// Visit `root` first. Continue with the remaining components in edge
    /// source order. The result depends on the chosen root and edge order.
    #[must_use]
    pub fn back_edges(&self, root: NodeIndex) -> Vec<EdgeIndex> {
        let mut edges = Vec::new();
        let ids = self.ids();
        let starts = std::iter::once(root).chain(
            self.graph
                .graph()
                .edges()
                .iter()
                .map(|e| ids[e.source_id()]),
        );
        self.finish(starts, |_, link| edges.push(link.edge));
        edges
    }

    /// Return the first directed cycle found by depth-first search.
    ///
    /// A self-loop counts as a cycle. Return `None` for an acyclic selection.
    #[must_use]
    pub fn cycle(&self) -> Option<Path> {
        self.topological_order().err().map(|cycle| cycle.witness)
    }

    /// Order all nodes so each selected edge goes from an earlier node to a later one.
    ///
    /// Isolated nodes are included. A graph may have more than one valid
    /// order. If the order fails, [`Cycle::witness`] shows the cycle.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{GraphSchema, NodeIndex};
    /// use graaf_analysis::{Analysis, Path};
    ///
    /// fn order_or_cycle<G: GraphSchema>(view: &Analysis<G>) -> Result<Vec<NodeIndex>, Path> {
    ///     view.topological_order().map_err(|cycle| cycle.witness().clone())
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Return [`Cycle`] if a directed cycle prevents ordering.
    pub fn topological_order(&self) -> Result<Vec<NodeIndex>, Cycle> {
        let mut cycle = None;
        let mut order = self.finish(self.graph.node_indices(), |stack, link| {
            if cycle.is_some() {
                return;
            }
            let start = stack.iter().take_while(|f| f.node != link.node).count();
            let nodes = stack[start..]
                .iter()
                .map(|f| f.node)
                .chain([link.node])
                .collect();
            let edges = stack[start + 1..]
                .iter()
                .filter_map(|f| f.via)
                .chain([link.edge])
                .collect();
            cycle = Some(Cycle {
                path: Segment::path(&[
                    Field(G::SCHEMA.edges),
                    Index(link.edge.index()),
                    Field(G::SCHEMA.to),
                ]),
                witness: Path { nodes, edges },
            });
        });
        if let Some(error) = cycle {
            return Err(error);
        }
        order.reverse();
        Ok(order)
    }

    /// Group nodes that can reach each other through selected edges.
    ///
    /// Every node belongs to one group. An isolated node forms a group
    /// of its own. The search makes two passes and uses the reverse index.
    #[must_use]
    pub fn strongly_connected_components(&self) -> Vec<Vec<NodeIndex>> {
        let order = self.finish(self.graph.node_indices(), |_, _| {});
        let mut seen = vec![false; self.len()];
        let mut components = Vec::new();
        let mut stack = Vec::new();
        for start in order.into_iter().rev() {
            if std::mem::replace(&mut seen[start.index()], true) {
                continue;
            }
            stack.push(start);
            let mut group = Vec::new();
            while let Some(node) = stack.pop() {
                group.push(node);
                for link in self.predecessors(node) {
                    if !std::mem::replace(&mut seen[link.node.index()], true) {
                        stack.push(link.node);
                    }
                }
            }
            components.push(group);
        }
        components
    }

    fn finish(
        &self,
        starts: impl Iterator<Item = NodeIndex>,
        mut back: impl FnMut(&[Frame], Link),
    ) -> Vec<NodeIndex> {
        let mut state = vec![Visit::New; self.len()];
        let mut finished = Vec::with_capacity(self.len());
        let mut stack = Vec::new();
        for root in starts {
            if state.get(root.index()) != Some(&Visit::New) {
                continue;
            }
            state[root.index()] = Visit::Active;
            stack.push(Frame {
                node: root,
                cursor: 0,
                via: None,
            });
            while let Some(frame) = stack.last_mut() {
                if let Some(&link) = self.graph.links_from(frame.node).get(frame.cursor) {
                    frame.cursor += 1;
                    if !self.includes(link.edge) {
                        continue;
                    }
                    match state[link.node.index()] {
                        Visit::New => {
                            state[link.node.index()] = Visit::Active;
                            stack.push(Frame {
                                node: link.node,
                                cursor: 0,
                                via: Some(link.edge),
                            });
                        }
                        Visit::Active => back(&stack, link),
                        Visit::Done => {}
                    }
                } else {
                    state[frame.node.index()] = Visit::Done;
                    finished.push(frame.node);
                    stack.pop();
                }
            }
        }
        finished
    }
}
