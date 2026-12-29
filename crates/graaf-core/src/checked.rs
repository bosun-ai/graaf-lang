use crate::{
    EdgeIndex, Link, NodeIndex, Reachability,
    adjacency::{Adjacency, index},
};
use graaf_schema::Segment;
use graaf_schema::Segment::{Field, Index};
use graaf_schema::{GraphSchema, Node, NodeIssue, Violation};

/// A document and a compact adjacency index checked together at construction.
/// Editing requires consuming this wrapper and checking the new value.
#[derive(Debug)]
pub struct Checked<G> {
    graph: G,
    adjacency: Adjacency,
}

impl<G: GraphSchema> Checked<G> {
    /// Resolve IDs, enforce the type's rules, and retain ordered adjacency.
    ///
    /// # Errors
    /// Returns the first duplicate ID, missing endpoint or violated rule.
    pub fn new(graph: G) -> Result<Self, Violation> {
        let schema = G::SCHEMA;
        let (adjacency, entry) = Adjacency::resolve(&graph)?;
        let checked = Self { graph, adjacency };
        if schema.rules.reachable {
            let root =
                entry.ok_or_else(|| Violation::at("entry", "reachability requires an entry"))?;
            checked.visit_from(root, |_| {})?;
        }
        if schema.rules.acyclic {
            checked.check_cycles()?;
        }
        Ok(checked)
    }

    /// Borrow the typed data without giving up the proof.
    pub fn graph(&self) -> &G {
        &self.graph
    }

    /// Discard the checked index and recover the original value.
    pub fn into_inner(self) -> G {
        self.graph
    }

    /// Iterate over dense target indices and borrowed edge weights in document
    /// order. An unknown source has no outgoing edges.
    pub fn outgoing(&self, source: usize) -> impl ExactSizeIterator<Item = (usize, &G::Edge)> {
        self.adjacency
            .arcs_from(source)
            .iter()
            .map(|arc| (arc.node.index(), &self.graph.edges()[arc.edge.index()]))
    }

    /// Resolve a dense position, returning nothing outside this graph.
    pub fn node_at(&self, index: usize) -> Option<NodeIndex> {
        self.graph.nodes().get(index)?;
        Some(NodeIndex(u32::try_from(index).ok()?))
    }

    /// Dense node positions in declaration order.
    pub fn node_indices(&self) -> impl ExactSizeIterator<Item = NodeIndex> {
        (0..u32::try_from(self.graph.nodes().len()).unwrap_or_default()).map(NodeIndex)
    }

    /// Original edge positions in declaration order.
    pub fn edge_indices(&self) -> impl ExactSizeIterator<Item = EdgeIndex> {
        (0..u32::try_from(self.graph.edges().len()).unwrap_or_default()).map(EdgeIndex)
    }

    /// Ordered outgoing links without allocating a separate adjacency list.
    pub fn links_from(&self, source: NodeIndex) -> &[Link] {
        self.adjacency.arcs_from(source.index())
    }

    /// Exact size of the two adjacency buffers, excluding payloads and allocation overhead.
    #[must_use]
    pub fn index_bytes(&self) -> usize {
        self.adjacency.bytes()
    }

    /// Produce a separately verifiable proof that all nodes are reachable
    /// from a dense node position. Normal parsing does not retain this proof.
    ///
    /// # Errors
    /// Returns an error if the root is absent or some node cannot be reached.
    pub fn reachability_from(&self, root: usize) -> Result<Reachability, Violation> {
        if root >= self.graph.nodes().len() {
            return Err(Violation::at("entry", "unknown root position"));
        }
        let mut tree_edges = Vec::with_capacity(self.graph.nodes().len() - 1);
        self.visit_from(index(root)?, |i| tree_edges.push(i))?;
        Ok(Reachability { tree_edges })
    }

    fn visit_from(&self, root: u32, mut discover: impl FnMut(u32)) -> Result<(), Violation> {
        let mut reached = vec![false; self.graph.nodes().len()];
        let mut stack = vec![root];
        reached[root as usize] = true;
        while let Some(node) = stack.pop() {
            for arc in self.adjacency.arcs_from(node as usize) {
                if !std::mem::replace(&mut reached[arc.node.index()], true) {
                    discover(arc.edge.0);
                    stack.push(arc.node.0);
                }
            }
        }
        if let Some(i) = reached.iter().position(|&visited| !visited) {
            let schema = G::SCHEMA;
            return Err(Violation::node(
                Segment::path(&[Field(schema.nodes), Index(i), Field(schema.id)]),
                NodeIssue::Unreachable,
                self.graph.nodes()[i].id(),
            ));
        }
        Ok(())
    }

    // Iterative DFS locates the actual back edge even on a very deep chain.
    fn check_cycles(&self) -> Result<(), Violation> {
        #[derive(Clone, Copy, PartialEq)]
        enum State {
            New,
            Active,
            Done,
        }
        let mut state = vec![State::New; self.graph.nodes().len()];
        let mut stack = Vec::new();
        for start in 0..state.len() {
            if state[start] != State::New {
                continue;
            }
            state[start] = State::Active;
            stack.push((start, self.adjacency.arcs_from(start).iter()));
            while let Some((node, edges)) = stack.last_mut() {
                let Some(arc) = edges.next() else {
                    state[*node] = State::Done;
                    stack.pop();
                    continue;
                };
                let target = arc.node.index();
                match state[target] {
                    State::Done => {}
                    State::New => {
                        state[target] = State::Active;
                        stack.push((target, self.adjacency.arcs_from(target).iter()));
                    }
                    State::Active => {
                        let schema = G::SCHEMA;
                        return Err(Violation::at(
                            Segment::path(&[
                                Field(schema.edges),
                                Index(arc.edge.index()),
                                Field(schema.to),
                            ]),
                            format!("cycle returns to '{}'", self.graph.nodes()[target].id()),
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}
