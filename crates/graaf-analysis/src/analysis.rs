use crate::reverse::Reverse;
use graaf_core::{Checked, EdgeIndex, Link, NodeIndex};
use graaf_schema::Segment;
use graaf_schema::Segment::Field;
use graaf_schema::{GraphSchema, Node, Violation};
use std::{collections::HashMap, sync::OnceLock};

/// Borrow a checked graph for additional queries.
pub trait Analyze<G: GraphSchema> {
    /// Create a view over every node and edge.
    ///
    /// The view borrows the graph. It allocates the ID lookup table and
    /// incoming edge index only when a query needs them. Use
    /// [`Analysis::select`] to restrict the edges for a query.
    fn analysis(&self) -> Analysis<'_, G>;
}
impl<G: GraphSchema> Analyze<G> for Checked<G> {
    fn analysis(&self) -> Analysis<'_, G> {
        Analysis {
            graph: self,
            ids: OnceLock::new(),
            reverse: OnceLock::new(),
            selected: None,
        }
    }
}

/// A read-only view of one checked graph.
///
/// Use [`Analyze::analysis`] to create a view. All returned positions
/// refer to the original graph, even after filtering.
///
/// # Examples
///
/// ```
/// use graaf::{Checked, Edge, GraphSchema, Node, NodeKind};
/// use graaf_analysis::Analyze;
///
/// #[derive(GraphSchema)]
/// struct Rail {
///     #[graaf(nodes)] stops: Vec<Stop>,
///     #[graaf(edges)] routes: Vec<Route>,
/// }
/// #[derive(Node)]
/// struct Stop {
///     #[graaf(id)] id: &'static str,
///     #[graaf(kind)] kind: Place,
/// }
/// #[derive(NodeKind)]
/// enum Place { Station }
/// #[derive(Edge)]
/// struct Route {
///     #[graaf(from)] from: &'static str,
///     #[graaf(to)] to: &'static str,
///     open: bool,
/// }
///
/// let rail = Checked::new(Rail {
///     stops: ["park", "lake", "pier"].map(|id| Stop { id, kind: Place::Station }).into(),
///     routes: vec![
///         Route { from: "park", to: "lake", open: true },
///         Route { from: "lake", to: "pier", open: true },
///         Route { from: "park", to: "pier", open: false },
///     ],
/// })?;
///
/// let all = rail.analysis();
/// let open = all.select(|route| route.open);
/// let park = open.node("park")?;
/// let lake = open.node("lake")?;
/// let pier = open.node("pier")?;
/// let path = open.shortest_path(park, pier).unwrap();
/// assert_eq!(path.nodes(), &[park, lake, pier]);
/// assert_eq!(path.edges().len(), 2);
/// assert!(open.dominates(park, lake, pier));
/// assert!(!all.dominates(park, lake, pier));
/// # Ok::<(), graaf::Violation>(())
/// ```
pub struct Analysis<'g, G: GraphSchema> {
    pub(crate) graph: &'g Checked<G>,
    ids: OnceLock<HashMap<&'g str, NodeIndex>>,
    reverse: OnceLock<Reverse>,
    pub(crate) selected: Option<Box<[bool]>>,
}

impl<'g, G: GraphSchema> Analysis<'g, G> {
    /// Keep only matching edges in a new view. All nodes remain present.
    ///
    /// Each call narrows the previous selection. The original view stays
    /// available for comparison. See [`Analysis`] for an example.
    #[must_use]
    pub fn select(&self, mut keep: impl FnMut(&G::Edge) -> bool) -> Self {
        let selected = self
            .graph
            .edge_indices()
            .zip(self.graph.graph().edges())
            .map(|(i, e)| self.includes(i) && keep(e))
            .collect();
        Self {
            selected: Some(selected),
            ..self.graph.analysis()
        }
    }

    pub(crate) fn ids(&self) -> &HashMap<&'g str, NodeIndex> {
        self.ids.get_or_init(|| {
            self.graph
                .graph()
                .nodes()
                .iter()
                .zip(self.graph.node_indices())
                .map(|(n, i)| (n.id(), i))
                .collect()
        })
    }

    /// Look up a node by stable ID, building the lookup table on first use.
    ///
    /// # Errors
    /// Reports an unknown ID at the schema's node collection.
    pub fn node(&self, id: &str) -> Result<NodeIndex, Violation> {
        self.ids().get(id).copied().ok_or_else(|| {
            Violation::at(
                Segment::path(&[Field(G::SCHEMA.nodes)]),
                format!("unknown node '{id}'"),
            )
        })
    }

    pub(crate) fn includes(&self, id: EdgeIndex) -> bool {
        self.selected
            .as_ref()
            .is_none_or(|selected| selected[id.index()])
    }
    pub(crate) fn len(&self) -> usize {
        self.graph.graph().nodes().len()
    }

    /// Visit outgoing links in edge declaration order.
    ///
    /// Each link points to a target node and the original edge. Parallel
    /// connections yield separate links. Only selected edges are included.
    pub fn successors(&self, source: NodeIndex) -> impl Iterator<Item = Link> + '_ {
        self.graph
            .links_from(source)
            .iter()
            .copied()
            .filter(|link| self.includes(link.edge))
    }

    /// Visit incoming links in edge declaration order.
    ///
    /// Each link points to a source node and the original edge. The first
    /// reverse lookup builds an index for this view's selection.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{GraphSchema, Violation};
    /// use graaf_analysis::Analysis;
    ///
    /// fn degrees<G: GraphSchema>(view: &Analysis<G>, id: &str) -> Result<(usize, usize), Violation> {
    ///     let node = view.node(id)?;
    ///     Ok((view.predecessors(node).count(), view.successors(node).count()))
    /// }
    /// ```
    pub fn predecessors(&self, target: NodeIndex) -> impl Iterator<Item = Link> + '_ {
        self.reverse
            .get_or_init(|| Reverse::new(self))
            .incoming(target)
            .iter()
            .copied()
    }
}
