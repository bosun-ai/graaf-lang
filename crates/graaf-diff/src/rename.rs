use crate::Error;
use graaf_analysis::Analysis;
use graaf_schema::{GraphSchema, Node};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// Identify a node across two revisions. Mappings apply simultaneously.
#[derive(Clone, Copy, Debug)]
pub struct Rename<'a> {
    /// ID of the existing node in the earlier graph.
    pub from: &'a str,
    /// ID of the same node in the later graph.
    pub to: &'a str,
}

#[derive(Default)]
pub(crate) struct Names<'a>(HashMap<&'a str, Cow<'a, str>>);

impl<'a> Names<'a> {
    /// Resolve simultaneous renames and reject missing or ambiguous endpoints.
    pub fn new<G: GraphSchema>(
        old: &Analysis<'_, G>,
        new: &Analysis<'_, G>,
        renames: &[Rename<'a>],
    ) -> Result<Self, Error> {
        let mut names = Self::default();
        let mut targets = HashSet::new();
        for (i, &Rename { from, to }) in renames.iter().enumerate() {
            if old.node(from).is_err() || names.0.insert(from, Cow::Borrowed(to)).is_some() {
                return Err(Error::at(
                    format!("renames[{i}].from"),
                    format!("unknown or repeated source '{from}'"),
                ));
            }
            if from == to || new.node(to).is_err() || !targets.insert(to) {
                return Err(Error::at(
                    format!("renames[{i}].to"),
                    format!("unknown, unchanged or repeated target '{to}'"),
                ));
            }
        }
        for (i, &Rename { from, to }) in renames.iter().enumerate() {
            if old.node(to).is_ok() && !names.0.contains_key(to) {
                return Err(Error::at(
                    format!("renames[{i}].to"),
                    format!("conflicts with existing node '{to}'"),
                ));
            }
            if new.node(from).is_ok() && !targets.contains(from) {
                return Err(Error::at(
                    format!("renames[{i}].from"),
                    format!("node '{from}' is still present"),
                ));
            }
        }
        Ok(names)
    }

    /// Compute a unique, nonempty comparison key for every node on one side.
    pub fn by<G: GraphSchema>(
        side: &str,
        graph: &'a G,
        identity: &impl Fn(&G::Node) -> String,
    ) -> Result<Self, Error> {
        let keys: HashMap<_, _> = graph
            .nodes()
            .iter()
            .map(|node| (node.id(), Cow::Owned(identity(node))))
            .collect();
        let names = Self(keys);
        let mut seen = HashSet::with_capacity(graph.nodes().len());
        for (i, node) in graph.nodes().iter().enumerate() {
            let key = names.resolve(node.id());
            if key.is_empty() || !seen.insert(key) {
                return Err(Error::at(
                    format!("{side}.{}[{i}].{}", G::SCHEMA.nodes, G::SCHEMA.id),
                    "missing or duplicate comparison key",
                ));
            }
        }
        Ok(names)
    }

    /// Return the comparison key for this ID, falling back to the original ID.
    pub fn resolve<'b>(&'b self, id: &'b str) -> &'b str {
        self.0.get(id).map_or(id, AsRef::as_ref)
    }
}
