use crate::{
    EdgeIndex, Link, NodeIndex, Reachability,
    adjacency::{Adjacency, index},
};
use graaf_schema::Segment;
use graaf_schema::Segment::{Field, Index};
use graaf_schema::{GraphSchema, Node, NodeIssue, Violation};

/// A graph that passed its schema's checks, together with its outgoing edges.
///
/// Borrow the records with [`Self::graph`]. Use [`Self::outgoing`] for
/// target positions and edge values, or [`Self::links_from`] if you also
/// need the original edge positions. Both preserve declaration order.
///
/// To edit the data, take it back with [`Self::into_inner`] and check the
/// result again with [`Self::new`].
#[derive(Debug)]
pub struct Checked<G> {
    graph: G,
    adjacency: Adjacency,
}

impl<G: GraphSchema> Checked<G> {
    /// Resolve IDs, check the graph rules and index outgoing edges.
    ///
    /// Pass `&graph` to check a borrowed value, or pass `graph` to move it
    /// into the result. The index borrows no strings and stores each node and
    /// edge position in 32 bits.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{Checked, Edge, GraphSchema, Node, NodeIssue, NodeKind};
    ///
    /// #[derive(GraphSchema)]
    /// struct Map {
    ///     #[graaf(nodes)] stops: Vec<Stop>,
    ///     #[graaf(edges)] routes: Vec<Route>,
    /// }
    /// #[derive(Node)]
    /// struct Stop {
    ///     #[graaf(id)] id: String,
    ///     #[graaf(kind)] kind: Place,
    /// }
    /// #[derive(NodeKind)]
    /// enum Place { Park }
    /// #[derive(Edge)]
    /// struct Route {
    ///     #[graaf(from)] from: String,
    ///     #[graaf(to)] to: String,
    /// }
    ///
    /// let map = Map {
    ///     stops: vec![Stop { id: "lake".into(), kind: Place::Park }],
    ///     routes: vec![],
    /// };
    /// let checked = Checked::new(map)?;
    /// assert_eq!(checked.node_indices().len(), 1);
    /// let mut map = checked.into_inner();
    /// map.routes.push(Route { from: "lake".into(), to: "pier".into() });
    /// let Err(error) = Checked::new(&map) else {
    ///     panic!("expected a missing target");
    /// };
    /// assert_eq!(error.node_issue(), Some((NodeIssue::MissingTarget, "pier")));
    /// # Ok::<(), graaf::Violation>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Return the first duplicate ID, unknown reference, failed graph rule
    /// or position that does not fit the index.
    pub fn new(graph: G) -> Result<Self, Violation> {
        let rules = graph.rules();
        if rules.unique_edges && rules.edge_key.is_some() {
            return Err(Violation::at(
                "rules.edge_key",
                "choose unique_edges or edge_key",
            ));
        }
        let (adjacency, entry) = Adjacency::resolve(&graph, rules)?;
        let checked = Self { graph, adjacency };
        if rules.reachable {
            let root =
                entry.ok_or_else(|| Violation::at("entry", "reachability requires an entry"))?;
            checked.visit_from(root, |_| {})?;
        }
        if rules.acyclic {
            checked.check_cycles()?;
        }
        Ok(checked)
    }

    /// Borrow the original typed data for as long as this graph is checked.
    pub fn graph(&self) -> &G {
        &self.graph
    }

    /// Consume the checked graph and return the input to [`Self::new`].
    /// This drops the index. Check the value again after changing it.
    pub fn into_inner(self) -> G {
        self.graph
    }

    /// Visit `(target_position, edge)` pairs in declaration order.
    ///
    /// `source` is a zero-based node position. Unknown positions and nodes
    /// without outgoing edges both give an empty iterator. Each parallel
    /// edge produces its own pair.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{Checked, GraphSchema, Node};
    ///
    /// fn destinations<G: GraphSchema>(map: &Checked<G>, source: usize) -> Vec<&str> {
    ///     let stops = map.graph().nodes();
    ///     map.outgoing(source).map(|(i, _)| stops[i].id()).collect()
    /// }
    /// ```
    pub fn outgoing(&self, source: usize) -> impl ExactSizeIterator<Item = (usize, &G::Edge)> {
        self.adjacency
            .arcs_from(source)
            .iter()
            .map(|arc| (arc.node.index(), &self.graph.edges()[arc.edge.index()]))
    }

    /// Convert a zero-based node position to a [`NodeIndex`].
    /// Return `None` if `index` is outside this graph.
    pub fn node_at(&self, index: usize) -> Option<NodeIndex> {
        self.graph.nodes().get(index)?;
        Some(NodeIndex(u32::try_from(index).ok()?))
    }

    /// Visit node positions in declaration order, including isolated nodes.
    pub fn node_indices(&self) -> impl ExactSizeIterator<Item = NodeIndex> {
        (0..u32::try_from(self.graph.nodes().len()).unwrap_or_default()).map(NodeIndex)
    }

    /// Visit edge positions in declaration order, including parallel edges.
    pub fn edge_indices(&self) -> impl ExactSizeIterator<Item = EdgeIndex> {
        (0..u32::try_from(self.graph.edges().len()).unwrap_or_default()).map(EdgeIndex)
    }

    /// Borrow all outgoing links of a node without allocating a list.
    ///
    /// Use a position obtained from this graph. Links follow the original
    /// edge order. Each [`Link`] gives both a target and an edge position.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{Checked, GraphSchema};
    ///
    /// fn first_edge<G: GraphSchema>(graph: &Checked<G>, start: usize) -> Option<&G::Edge> {
    ///     let node = graph.node_at(start)?;
    ///     let link = graph.links_from(node).first()?;
    ///     Some(&graph.graph().edges()[link.edge.index()])
    /// }
    /// ```
    pub fn links_from(&self, source: NodeIndex) -> &[Link] {
        self.adjacency.arcs_from(source.index())
    }

    /// Return the bytes occupied by the offset and link slices.
    ///
    /// This excludes the graph records, temporary memory used during checks
    /// and allocator overhead.
    #[must_use]
    pub fn index_bytes(&self) -> usize {
        self.adjacency.bytes()
    }

    /// Record a spanning tree from a zero-based node position.
    ///
    /// This walks all edge kinds, even if the schema does not require
    /// reachability. Normal parsing does not retain the tree. Call
    /// [`Reachability::verify`] to check it against the original data.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{Checked, GraphSchema, Violation};
    ///
    /// fn check_root<G: GraphSchema>(graph: &Checked<G>, root: usize) -> Result<(), Violation> {
    ///     let tree = graph.reachability_from(root)?;
    ///     assert!(tree.verify(graph.graph(), root));
    ///     assert_eq!(tree.tree_edges.len() + 1, graph.node_indices().len());
    ///     Ok(())
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Return a [`Violation`] if the root is absent or some node cannot
    /// be reached from it.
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
