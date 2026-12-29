use crate::EdgeVariant;

/// Describe the names, payloads and endpoint rules of an edge enum.
///
/// On `Option<T>`, a missing value uses the default declared by `T`.
/// This lets a host distinguish an omitted kind from an explicit default
/// while applying the same endpoint checks to both.
///
/// # Examples
///
/// ```
/// use graaf::EdgeKind;
///
/// #[derive(EdgeKind)]
/// enum Link {
///     #[graaf(default)] Uses,
///     Declares { line: u32 },
/// }
///
/// let implicit: Option<Link> = None;
/// assert_eq!(implicit.port(), Some("uses"));
/// assert!(!implicit.missing());
/// assert_eq!(Link::Declares { line: 12 }.port(), Some("declares"));
/// ```
pub trait EdgeKind {
    /// Named variants in declaration order. An untagged condition has no entry.
    const PORTS: &'static [EdgeVariant];
    /// Variant implied by a plain `->`, if the enum defines one.
    const DEFAULT: Option<&'static EdgeVariant> = None;
    /// Graaf name of [`Self::DEFAULT`], when present.
    const DEFAULT_PORT: Option<&'static str> = match Self::DEFAULT {
        Some(kind) => Some(kind.name),
        None => None,
    };
    /// Whether this field can represent an omitted variant with `None`.
    const OPTIONAL: bool = false;
    /// Whether the host accepts an untagged string condition.
    const ALLOWS_CUSTOM: bool = false;

    /// Return the effective kind, including the default for an omitted value.
    /// An untagged condition has no named variant.
    fn variant(&self) -> Option<&'static EdgeVariant>;
    /// Return the Graaf name of [`Self::variant`], if any.
    fn port(&self) -> Option<&'static str> {
        self.variant().map(|kind| kind.name)
    }
    /// Return `true` for an omitted value with no default.
    fn missing(&self) -> bool {
        false
    }
}

impl<T: EdgeKind> EdgeKind for Option<T> {
    const PORTS: &'static [EdgeVariant] = T::PORTS;
    const DEFAULT: Option<&'static EdgeVariant> = T::DEFAULT;
    const OPTIONAL: bool = true;
    const ALLOWS_CUSTOM: bool = T::ALLOWS_CUSTOM;

    fn variant(&self) -> Option<&'static EdgeVariant> {
        self.as_ref().map_or(T::DEFAULT, T::variant)
    }

    fn missing(&self) -> bool {
        self.is_none() && T::DEFAULT.is_none()
    }
}

/// A directed connection between two node IDs.
///
/// Parallel connections have separate positions, even when both endpoint
/// IDs match. Use a schema rule to disallow duplicates.
///
/// # Examples
///
/// ```
/// use graaf::{Edge, EdgeKind};
///
/// #[derive(EdgeKind)]
/// enum Kind { Calls, Imports }
///
/// #[derive(Edge)]
/// struct Link {
///     #[graaf(from)] caller: String,
///     #[graaf(to)] callee: String,
///     #[graaf(kind)] relation: Kind,
/// }
///
/// let link = Link { caller: "main".into(), callee: "run".into(), relation: Kind::Calls };
/// assert_eq!(link.source_id(), "main");
/// assert_eq!(link.port(), Some("calls"));
/// assert_eq!(link.target_id(), "run");
/// ```
pub trait Edge {
    /// Serialized field that stores the source node ID.
    const FROM: &'static str;
    /// Serialized field that stores the target node ID.
    const TO: &'static str;
    /// Serialized field for the kind or outcome, if present.
    const PORT: Option<&'static str> = None;
    /// Named kinds this edge record can carry.
    const PORTS: &'static [EdgeVariant] = &[];
    /// Graaf name used for a plain arrow, if any.
    const DEFAULT_PORT: Option<&'static str> = None;
    /// Whether a plain arrow is invalid because the kind has no default.
    const KIND_REQUIRED: bool = false;
    /// Whether a string condition can appear in the edge record.
    const ALLOWS_CUSTOM: bool = false;
    /// Default to write into a non-optional kind field for a plain arrow.
    const IMPLICIT: Option<&'static EdgeVariant> = None;

    /// Borrow the ID at the tail of this arrow.
    fn source_id(&self) -> &str;
    /// Borrow the ID at the head of this arrow.
    fn target_id(&self) -> &str;

    /// Return the effective relationship, or `None` for an unnamed edge.
    fn variant(&self) -> Option<&'static EdgeVariant> {
        None
    }
    /// Return the Graaf kind name used when matching connections.
    fn port(&self) -> Option<&'static str> {
        self.variant().map(|kind| kind.name)
    }
    /// Return `true` if this edge omits a required kind.
    fn missing_kind(&self) -> bool {
        false
    }
}

/// Actual source outcomes that can take a particular edge, in diagnostic order.
/// A routing label alone need not describe the result of the operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcomes {
    /// This edge is possible, but cannot prove a fact about its source.
    Unknown,
    /// Exactly one named result.
    One(&'static str),
    /// Multiple possible outcomes. An empty set disables the edge in this model.
    AnyOf(&'static [&'static str]),
}
