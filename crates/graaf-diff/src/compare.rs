use crate::{
    Change, Edit, Error, Policy, Rename, Status, matching::Matching, payload::Payload,
    rename::Names,
};
use graaf_analysis::{Analyze, Claim};
use graaf_core::Checked;
use graaf_schema::{Edge, GraphSchema, Node, Rules};
use serde::Serialize;

/// Data changes and policy results for two checked graphs.
///
/// Print with `Display` for a summary or use Serde to export the report.
#[must_use]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Comparison<'a> {
    changes: Vec<Change>,
    policies: Vec<Policy<'a>>,
}

impl<'a> Comparison<'a> {
    /// Borrow the changes in report order. See [`Change`] for the ordering.
    #[must_use]
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }
    /// Borrow the results in claim order, including unchanged verdicts.
    #[must_use]
    pub fn policies(&self) -> &[Policy<'a>] {
        &self.policies
    }
    /// Return whether the data and all policy statuses are unchanged.
    ///
    /// An unchanged policy may fail in both revisions. Check the [`Policy`]
    /// results before accepting a change.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty() && !self.policies.iter().any(Policy::changed)
    }
}

/// Compare two checked graphs by node ID and check the same claims on each.
///
/// Supply [`Rename`] pairs for known ID changes. Renames are simultaneous
/// and affect matching only. Claims use the IDs you give them in both
/// graphs. The schema's edge key distinguishes parallel connections.
///
/// # Examples
///
/// Adding a shortcut keeps the destination reachable but removes a
/// guarantee that every path visits the lake.
///
/// ```
/// use graaf::{Edge, GraphSchema, Node, NodeKind};
/// use graaf_analysis::Claim;
/// use graaf_diff::{Status, compare};
/// use serde::{Deserialize, Serialize};
///
/// #[derive(GraphSchema, Deserialize, Serialize)]
/// struct Map {
///     #[graaf(nodes)] stops: Vec<Stop>,
///     #[graaf(edges)] routes: Vec<Route>,
/// }
/// #[derive(Node, Deserialize, Serialize)]
/// struct Stop {
///     #[graaf(id)] id: String,
///     #[graaf(kind)] kind: Place,
/// }
/// #[derive(NodeKind, Deserialize, Serialize)]
/// enum Place { Park }
/// #[derive(Edge, Deserialize, Serialize)]
/// struct Route {
///     #[graaf(from)] from: String,
///     #[graaf(to)] to: String,
/// }
///
/// let before = graaf::from_str::<Map>(
///     "Map { a: Park lake: Park b: Park a -> lake -> b }",
/// )?;
/// let after = graaf::from_str::<Map>(
///     "Map { a: Park lake: Park b: Park a -> lake -> b a -> b }",
/// )?;
/// let via_lake = Claim::Checkpoint { from: "a", through: "lake", to: "b" };
/// let report = compare(&before, &after, &[], &[via_lake])?;
/// assert_eq!(report.changes().len(), 1);
/// let policy = &report.policies()[0];
/// assert!(policy.changed());
/// assert_eq!(policy.before, Status::Proven);
/// assert!(matches!(policy.after, Status::Counterexample { .. }));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Return an error for an ambiguous or missing rename, a serialization
/// failure, different edge identity rules or data inconsistent with the
/// checked graph. A claim that cannot run appears as [`Status::Invalid`] or
/// [`Status::Unsupported`].
pub fn compare<'a, G: GraphSchema + Serialize>(
    before: &Checked<G>,
    after: &Checked<G>,
    renames: &[Rename<'_>],
    claims: &[Claim<'a>],
) -> Result<Comparison<'a>, Error> {
    let (left, right) = (before.analysis(), after.analysis());
    let names = Names::new(&left, &right, renames)?;
    let (old, new) = (before.graph(), after.graph());
    let mut changes: Vec<_> = renames
        .iter()
        .map(|r| Change::Rename {
            from: r.from.into(),
            to: r.to.into(),
        })
        .collect();
    compare_items(old, new, &names, &Names::default(), &mut changes)?;
    let policies = claims
        .iter()
        .map(|&claim| Policy {
            claim,
            before: Status::of(old, &left, claim),
            after: Status::of(new, &right, claim),
        })
        .collect();
    Ok(Comparison { changes, policies })
}

/// Compare two exports using a stable key supplied by the host.
///
/// Use this when local node IDs change on each export. The report uses
/// the returned keys to identify nodes and edge endpoints. It contains
/// no policies. Use [`compare`] to evaluate claims with stable node IDs.
///
/// # Examples
///
/// ```
/// use graaf::{Checked, GraphSchema, Node};
/// use graaf_diff::{Comparison, Error, compare_by};
/// use serde::Serialize;
///
/// fn compare_names<G: GraphSchema + Serialize>(
///     before: &Checked<G>,
///     after: &Checked<G>,
/// ) -> Result<Comparison<'static>, Error> {
///     compare_by(before, after, |node| node.id().to_ascii_lowercase())
/// }
/// ```
///
/// # Errors
///
/// Return an error for an empty key, a duplicate key on either side,
/// a serialization failure, different edge identity rules or data
/// inconsistent with the checked graph.
pub fn compare_by<G: GraphSchema + Serialize>(
    before: &Checked<G>,
    after: &Checked<G>,
    identity: impl Fn(&G::Node) -> String,
) -> Result<Comparison<'static>, Error> {
    let (old, new) = (before.graph(), after.graph());
    let names = Names::by("before", old, &identity)?;
    let current = Names::by("after", new, &identity)?;
    let mut changes = Vec::new();
    compare_items(old, new, &names, &current, &mut changes)?;
    Ok(Comparison {
        changes,
        policies: Vec::new(),
    })
}

pub(super) fn compare_items<G: GraphSchema + Serialize>(
    old: &G,
    new: &G,
    names: &Names<'_>,
    current: &Names<'_>,
    changes: &mut Vec<Change>,
) -> Result<(), Error> {
    let before = old.rules();
    let after = new.rules();
    if before.unique_edges != after.unique_edges {
        return Err(Error::at(
            "after.rules.unique_edges",
            "both revisions must use the same unique_edges setting",
        ));
    }
    if before.edge_key != after.edge_key {
        return Err(Error::at(
            "after.rules.edge_key",
            "both revisions must use the same edge key",
        ));
    }
    let mut a = Payload::read("before", old, names)?;
    let mut b = Payload::read("after", new, current)?;
    a.compare_fields(&mut b, changes);

    let ids = old
        .nodes()
        .iter()
        .map(|n| names.resolve(n.id()))
        .collect::<Vec<_>>();
    let next = new
        .nodes()
        .iter()
        .map(|n| current.resolve(n.id()))
        .collect::<Vec<_>>();
    let nodes = Matching::new(&ids, &next, &a.nodes, &b.nodes);
    nodes.report(
        G::SCHEMA.nodes,
        a.nodes,
        b.nodes,
        |edit| {
            let id = edit
                .names(names, current)
                .resolve(edit.item(old.nodes(), new.nodes()).id())
                .to_owned();
            Change::Node { id, edit }
        },
        changes,
    );

    let edges = Matching::new(
        &keys(old, names, before),
        &keys(new, current, after),
        &a.edges,
        &b.edges,
    );
    edges.report(
        G::SCHEMA.edges,
        a.edges,
        b.edges,
        |edit| {
            let edge = edit.item(old.edges(), new.edges());
            let scope = edit.names(names, current);
            Change::Edge {
                from: scope.resolve(edge.source_id()).into(),
                to: scope.resolve(edge.target_id()).into(),
                kind: edge.port(),
                edit,
            }
        },
        changes,
    );

    Ok(())
}

impl Edit {
    fn names<'a, 'b>(&self, old: &'a Names<'b>, new: &'a Names<'b>) -> &'a Names<'b> {
        if matches!(self, Self::Removed { .. }) {
            old
        } else {
            new
        }
    }

    pub(super) fn item<'a, T>(&self, old: &'a [T], new: &'a [T]) -> &'a T {
        match *self {
            Self::Removed { index, .. } => &old[index],
            Self::Added { index, .. }
            | Self::Updated {
                after_index: index, ..
            } => &new[index],
        }
    }
}

fn keys<'a, G: GraphSchema>(
    graph: &'a G,
    names: &'a Names<'_>,
    rules: Rules,
) -> Vec<impl Eq + std::hash::Hash + 'a> {
    #[derive(PartialEq, Eq, Hash)]
    enum Key<K> {
        Endpoints,
        Kind(Option<&'static str>),
        Host(K),
    }

    graph
        .edges()
        .iter()
        .map(|edge| {
            let key = if rules.unique_edges {
                Key::Endpoints
            } else if rules.edge_key.is_some() {
                Key::Host(G::edge_key(edge))
            } else {
                Key::Kind(edge.port())
            };
            (
                names.resolve(edge.source_id()),
                names.resolve(edge.target_id()),
                key,
            )
        })
        .collect()
}
