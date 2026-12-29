use crate::Checked;
use graaf_schema::GraphSchema;

impl<G: GraphSchema> Checked<G> {
    /// Build a `petgraph` directed graph that borrows the node and edge values.
    ///
    /// Enable the `petgraph` feature to use this adapter. It allocates a new
    /// graph structure and keeps isolated nodes, self-loops and parallel
    /// edges. Node positions match. For edge positions and declaration order,
    /// use [`Self::links_from`] on the original graph.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{Checked, GraphSchema};
    ///
    /// fn has_cycle<G: GraphSchema>(graph: &Checked<G>) -> bool {
    ///     petgraph::algo::is_cyclic_directed(&graph.to_petgraph())
    /// }
    /// ```
    pub fn to_petgraph(&self) -> petgraph::graph::DiGraph<&G::Node, &G::Edge> {
        let nodes = self.graph().nodes();
        let mut graph =
            petgraph::graph::DiGraph::with_capacity(nodes.len(), self.graph().edges().len());
        for node in nodes {
            graph.add_node(node);
        }
        for source in 0..nodes.len() {
            for (target, edge) in self.outgoing(source) {
                graph.add_edge(
                    petgraph::graph::NodeIndex::new(source),
                    petgraph::graph::NodeIndex::new(target),
                    edge,
                );
            }
        }
        graph
    }
}
