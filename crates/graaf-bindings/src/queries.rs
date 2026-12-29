use graaf::{Analysis, Analyze, Checked, GraphSchema, Node, NodeIndex, Violation};
use serde::{Deserialize, Serialize};

/// A directed walk. Node IDs are in visit order and edges are zero-based arrow indices.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
pub(crate) struct Path<'a> {
    nodes: Vec<&'a str>,
    edges: Vec<usize>,
}

/// One adjacent node and the arrow that reaches it.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
pub(crate) struct Link<'a> {
    node: &'a str,
    edge: usize,
}

/// A neighbor and arrow given as positions in their original collections.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
pub(crate) struct IndexedLink {
    /// Position of the target in the node collection.
    pub node: usize,
    /// Position of the arrow in the edge collection.
    pub edge: usize,
}

/// Either every node in topological order or a cycle that prevents such an order.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub(crate) enum Order<'a> {
    Sorted { order: Vec<&'a str> },
    Cyclic { cycle: Path<'a>, path: String },
}

/// Arrow positions in discovery order, suitable for independent verification.
#[derive(Deserialize, Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Reachability {
    pub tree_edges: Vec<u32>,
}

/// Keep the checked graph beside its view so positions can cross the boundary as IDs.
pub(crate) struct View<'g, G: GraphSchema> {
    graph: &'g G,
    pub analysis: Analysis<'g, G>,
}

impl<'g, G: GraphSchema> View<'g, G> {
    pub fn new(checked: &'g Checked<G>, selection: Option<Vec<usize>>) -> Result<Self, Violation> {
        let mut analysis = checked.analysis();
        if let Some(indices) = selection {
            let mut selected = vec![false; checked.graph().edges().len()];
            for (position, index) in indices.into_iter().enumerate() {
                let Some(slot) = selected.get_mut(index) else {
                    return Err(Violation::at(
                        format!("selection[{position}]"),
                        "unknown edge position",
                    ));
                };
                *slot = true;
            }
            let mut flags = selected.into_iter();
            analysis = analysis.select(|_| flags.next().unwrap_or_default());
        }
        Ok(Self {
            graph: checked.graph(),
            analysis,
        })
    }

    pub fn id(&self, index: NodeIndex) -> &'g str {
        self.graph.nodes()[index.index()].id()
    }

    pub fn ids(&self, nodes: &[NodeIndex]) -> Vec<&'g str> {
        nodes.iter().map(|&index| self.id(index)).collect()
    }

    pub fn path(&self, path: &graaf::Path) -> Path<'g> {
        Path {
            nodes: self.ids(path.nodes()),
            edges: path.edges().iter().map(|edge| edge.index()).collect(),
        }
    }

    pub fn links(&self, links: impl Iterator<Item = graaf::Link>) -> Vec<Link<'g>> {
        links
            .map(|link| Link {
                node: self.id(link.node),
                edge: link.edge.index(),
            })
            .collect()
    }

    pub fn order(&self) -> Order<'g> {
        match self.analysis.topological_order() {
            Ok(order) => Order::Sorted {
                order: self.ids(&order),
            },
            Err(error) => Order::Cyclic {
                cycle: self.path(error.witness()),
                path: error.path,
            },
        }
    }
}
