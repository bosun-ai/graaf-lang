use crate::Analysis;
use graaf_core::{Link, NodeIndex};
use graaf_schema::{Edge, GraphSchema};

/// Prefix sums and a flat buffer avoid allocating a vector per station.
pub(super) struct Reverse {
    offsets: Box<[u32]>,
    links: Box<[Link]>,
}

impl Reverse {
    /// Index selected edges by target while preserving original edge order.
    pub fn new<G: GraphSchema>(analysis: &Analysis<'_, G>) -> Self {
        let graph = analysis.graph;
        let mut offsets = vec![0u32; analysis.len() + 1];
        for source in graph.node_indices() {
            for link in analysis.successors(source) {
                offsets[link.node.index() + 1] += 1;
            }
        }
        for i in 1..offsets.len() {
            offsets[i] += offsets[i - 1];
        }
        let mut links = vec![Link::default(); offsets[analysis.len()] as usize];
        let ids = analysis.ids();
        for (edge, data) in graph.edge_indices().zip(graph.graph().edges()) {
            if !analysis.includes(edge) {
                continue;
            }
            let cursor = &mut offsets[ids[data.target_id()].index()];
            links[*cursor as usize] = Link {
                node: ids[data.source_id()],
                edge,
            };
            *cursor += 1;
        }
        offsets.rotate_right(1);
        offsets[0] = 0;
        Self {
            offsets: offsets.into_boxed_slice(),
            links: links.into_boxed_slice(),
        }
    }

    /// Borrow the incoming links of this node, or an empty slice outside the graph.
    pub fn incoming(&self, node: NodeIndex) -> &[Link] {
        let Some([a, b]) = self
            .offsets
            .get(node.index()..)
            .and_then(|tail| tail.first_chunk::<2>())
        else {
            return &[];
        };
        &self.links[*a as usize..*b as usize]
    }
}
