use crate::{Kind, Requirement};

/// List the kinds a node can have and identify the current one.
///
/// # Examples
///
/// ```
/// use graaf::NodeKind;
///
/// #[derive(NodeKind)]
/// enum Place { Station { lines: u8 }, Interchange }
///
/// let station = Place::Station { lines: 4 };
/// assert_eq!(station.kind_name(), "Station");
/// assert_eq!(Place::KINDS.len(), 2);
/// ```
pub trait NodeKind {
    /// All declared node variants, in enum order.
    const KINDS: &'static [Kind];
    /// Return the Graaf variant name, independent of any Serde rename.
    fn kind_name(&self) -> &'static str;
}

/// A node identified by a stable string within its graph.
///
/// The ID names the node across edits. Its position can change when nodes
/// are inserted, removed or reordered.
///
/// # Examples
///
/// ```
/// use graaf::{Node, NodeKind, Requirements};
///
/// #[derive(NodeKind)]
/// enum Action { Inspect, Ship }
///
/// #[derive(Node)]
/// struct Step {
///     #[graaf(id)] name: String,
///     #[graaf(kind)] action: Action,
///     #[graaf(requires)] needs: Option<Requirements>,
/// }
///
/// let step = Step {
///     name: "ship".into(),
///     action: Action::Ship,
///     needs: Some("review.pass".parse()?),
/// };
/// assert_eq!(step.id(), "ship");
/// assert_eq!(step.requirements()[0].node(), "review");
/// # Ok::<(), graaf::Violation>(())
/// ```
pub trait Node {
    /// Serialized field containing the node ID.
    const ID: &'static str;
    /// Serialized kind field, or `None` for a flattened, externally tagged enum.
    const ACTION: Option<&'static str>;
    /// Kinds supported by this node record.
    const KINDS: &'static [Kind];
    /// Return the Graaf kind name used in endpoint checks.
    fn kind_name(&self) -> &'static str;
    /// Serialized field for requirements, or `None` if unsupported.
    const REQUIRES: Option<&'static str> = None;

    /// Borrow the ID used to resolve the entry, endpoints and requirements.
    fn id(&self) -> &str;

    /// Borrow all the facts that must hold on arrival, in declaration order.
    fn requirements(&self) -> &[Requirement] {
        self.requirement().map_or(&[], std::slice::from_ref)
    }

    /// Return the only required fact, or `None` for zero or several facts.
    /// Use [`Self::requirements`] to handle any number of facts.
    fn requirement(&self) -> Option<&Requirement> {
        None
    }
}
