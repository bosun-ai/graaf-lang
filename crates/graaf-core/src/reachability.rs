use graaf_schema::{Edge, GraphSchema, Node};
use std::collections::HashSet;

/// A spanning tree, as original edge positions in discovery order.
/// The caller supplies the requested root independently when checking this witness.
/// This certifies reachability only. Other rules still require [`crate::Checked::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reachability {
    /// Zero-based edge positions. Each edge must lead from a reached node to a new one.
    pub tree_edges: Vec<u32>,
}

impl Reachability {
    /// Check the tree against the original records and a zero-based root.
    ///
    /// Return `false` for an unknown root, an invalid edge position, a step
    /// that fails to reach a new node or an incomplete tree. Supply the root
    /// you intended to check. See [`crate::Checked::reachability_from`] for
    /// an example.
    pub fn verify<G: GraphSchema>(&self, graph: &G, root: usize) -> bool {
        let nodes = graph.nodes();
        let Some(start) = nodes.get(root) else {
            return false;
        };
        if self.tree_edges.len() != nodes.len() - 1 {
            return false;
        }
        let mut reached = HashSet::with_capacity(nodes.len());
        reached.insert(start.id());
        for &i in &self.tree_edges {
            let Some(edge) = graph.edges().get(i as usize) else {
                return false;
            };
            if !reached.contains(edge.source_id()) || !reached.insert(edge.target_id()) {
                return false;
            }
        }
        // Removing the IDs also rejects duplicate vertices and nonexistent targets.
        nodes.iter().all(|node| reached.remove(node.id()))
    }
}
