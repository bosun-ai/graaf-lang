use crate::Analysis;
use graaf_core::{EdgeIndex, Link, NodeIndex};
use graaf_schema::GraphSchema;
use std::collections::VecDeque;

/// A walk through the selected graph. The zero-edge path contains one vertex.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Path {
    pub(crate) nodes: Vec<NodeIndex>,
    pub(crate) edges: Vec<EdgeIndex>,
}
impl Path {
    /// Return the nodes in visit order, including both endpoints.
    /// A cycle repeats its starting node at the end.
    #[must_use]
    pub fn nodes(&self) -> &[NodeIndex] {
        &self.nodes
    }
    /// Return the edge used for each step, in visit order. The first edge
    /// connects `nodes()[0]` to `nodes()[1]` when a step exists.
    #[must_use]
    pub fn edges(&self) -> &[EdgeIndex] {
        &self.edges
    }

    fn trace(start: NodeIndex, mut at: NodeIndex, parent: &[Option<Link>]) -> Self {
        let mut nodes = vec![at];
        let mut edges = Vec::new();
        while at != start {
            let link = parent[at.index()].expect("discovered node has a predecessor");
            nodes.push(link.node);
            edges.push(link.edge);
            at = link.node;
        }
        nodes.reverse();
        edges.reverse();
        Self { nodes, edges }
    }
}

impl<G: GraphSchema> Analysis<'_, G> {
    /// List the nodes reachable from `start` in breadth-first order.
    ///
    /// The starting node comes first. Each node appears at most once.
    /// An out-of-range start returns an empty list.
    #[must_use]
    pub fn reachable_from(&self, start: NodeIndex) -> Vec<NodeIndex> {
        self.reachable_avoiding(start, None)
    }

    pub(crate) fn reachable_avoiding(
        &self,
        start: NodeIndex,
        skip: Option<NodeIndex>,
    ) -> Vec<NodeIndex> {
        if start.index() >= self.len() || Some(start) == skip {
            return Vec::new();
        }
        let mut seen = vec![false; self.len()];
        seen[start.index()] = true;
        let mut order = vec![start];
        let mut i = 0;
        while i < order.len() {
            for link in self.successors(order[i]) {
                if Some(link.node) != skip && !std::mem::replace(&mut seen[link.node.index()], true)
                {
                    order.push(link.node);
                }
            }
            i += 1;
        }
        order
    }

    /// Find a path with the fewest selected edges.
    ///
    /// Break ties by declaration order. Edge payloads such as distance or
    /// cost do not affect the search. A node reaches itself in zero edges.
    /// Return `None` for an unknown position or a disconnected target.
    #[must_use]
    pub fn shortest_path(&self, start: NodeIndex, target: NodeIndex) -> Option<Path> {
        self.avoiding(start, target, None)
    }

    /// Return whether every path from `start` to `target` visits `checkpoint`.
    ///
    /// The target must be reachable. Both endpoints count as visited, even
    /// on a path with no edges. See [`Analysis`] for a route filtering example.
    #[must_use]
    pub fn dominates(&self, start: NodeIndex, checkpoint: NodeIndex, target: NodeIndex) -> bool {
        self.shortest_path(start, target).is_some()
            && self.avoiding(start, target, Some(checkpoint)).is_none()
    }

    pub(crate) fn avoiding(
        &self,
        start: NodeIndex,
        target: NodeIndex,
        skip: Option<NodeIndex>,
    ) -> Option<Path> {
        if start.index() >= self.len() || target.index() >= self.len() || skip == Some(start) {
            return None;
        }
        let mut parent = vec![None; self.len()];
        let mut waiting = VecDeque::from([start]);
        while let Some(node) = waiting.pop_front() {
            if node == target {
                return Some(Path::trace(start, target, &parent));
            }
            for Link { node: next, edge } in self.successors(node) {
                if next != start && skip != Some(next) && parent[next.index()].is_none() {
                    parent[next.index()] = Some(Link { node, edge });
                    waiting.push_back(next);
                }
            }
        }
        None
    }

    /// Visit paths without repeated nodes, in edge declaration order.
    ///
    /// Return at most `limit` paths of at most `max_edges` edges each.
    /// The iterator searches on demand. A path from a node to itself has
    /// zero edges. Even a small result limit can require exploring many
    /// dead ends, so set a length limit appropriate for the graph.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{GraphSchema, Violation};
    /// use graaf_analysis::{Analysis, Path};
    ///
    /// fn alternatives<G: GraphSchema>(view: &Analysis<G>) -> Result<Vec<Path>, Violation> {
    ///     let start = view.node("park")?;
    ///     let end = view.node("pier")?;
    ///     Ok(view.simple_paths(start, end, 4, 3).collect()) // Up to 3 paths, at most 4 edges each.
    /// }
    /// ```
    pub fn simple_paths(
        &self,
        start: NodeIndex,
        target: NodeIndex,
        max_edges: usize,
        limit: usize,
    ) -> impl Iterator<Item = Path> + '_ {
        let mut active = vec![false; self.len()];
        let mut path = Path {
            nodes: vec![start],
            edges: Vec::new(),
        };
        let mut cursors = Vec::new();
        if start.index() < self.len() && target.index() < self.len() {
            active[start.index()] = true;
            cursors.push(0);
        }
        let mut remaining = limit;
        std::iter::from_fn(move || {
            while remaining > 0 {
                let cursor = cursors.last_mut()?;
                let node = *path.nodes.last()?;
                if node != target
                    && path.edges.len() < max_edges
                    && let Some(&link) = self.graph.links_from(node).get(*cursor)
                {
                    *cursor += 1;
                    if self.includes(link.edge) && !active[link.node.index()] {
                        active[link.node.index()] = true;
                        path.nodes.push(link.node);
                        path.edges.push(link.edge);
                        cursors.push(0);
                    }
                    continue;
                }
                let found = (node == target).then(|| path.clone());
                active[node.index()] = false;
                cursors.pop();
                path.edges.pop();
                path.nodes.pop();
                if found.is_some() {
                    remaining -= 1;
                    return found;
                }
            }
            None
        })
    }
}
