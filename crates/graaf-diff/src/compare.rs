use crate::{
    Change, Edit, Error, Policy, Rename, Status, matching::Matching, payload::Payload,
    rename::Names,
};
use graaf_analysis::{Analyze, Claim};
use graaf_core::Checked;
use graaf_schema::{Edge, GraphSchema, Node};
use serde::Serialize;

/// A stable machine-readable report. The human summary is available via Display.
#[must_use]
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Comparison<'a> {
    changes: Vec<Change>,
    policies: Vec<Policy<'a>>,
}

impl<'a> Comparison<'a> {
    #[must_use]
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }
    /// Includes unchanged claims so callers can require positive evidence.
    #[must_use]
    pub fn policies(&self) -> &[Policy<'a>] {
        &self.policies
    }
    /// No graph change and no change of verdict. This is not a policy check.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty() && !self.policies.iter().any(Policy::changed)
    }
}

/// Compare checked revisions. Only explicit node mappings carry identity across
/// names. Claims keep their original names, independently of document edits.
///
/// # Errors
/// A rename must identify exactly one original and one new node. The serialized
/// collections and references must agree with the host's checked schema.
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

/// Compare two exports by an explicit, stable host identity. Display aliases
/// may be reused between exports. Returned subjects use the supplied keys.
/// Evaluate policies separately in each document's local vocabulary.
///
/// # Errors
/// Keys must be nonempty and unique on each side. Serialized references and
/// collections must agree with the checked graph.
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

fn compare_items<G: GraphSchema + Serialize>(
    old: &G,
    new: &G,
    names: &Names<'_>,
    current: &Names<'_>,
    changes: &mut Vec<Change>,
) -> Result<(), Error> {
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

    let edges = Matching::new(&keys(old, names), &keys(new, current), &a.edges, &b.edges);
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

    fn item<'a, T>(&self, old: &'a [T], new: &'a [T]) -> &'a T {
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
) -> Vec<impl Eq + std::hash::Hash + 'a> {
    graph
        .edges()
        .iter()
        .map(|edge| {
            (
                names.resolve(edge.source_id()),
                names.resolve(edge.target_id()),
                (!G::SCHEMA.rules.unique_edges).then(|| G::edge_key(edge)),
            )
        })
        .collect()
}
