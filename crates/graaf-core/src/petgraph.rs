use crate::Checked;
use graaf_schema::GraphSchema;

impl<G: GraphSchema> Checked<G> {
    /// Borrow node and edge payloads, retaining isolated nodes, self-loops and
    /// parallel edges. Use [`Self::outgoing`] for source order.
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
