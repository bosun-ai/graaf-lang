use crate::EdgeVariant;

/// Vocabulary of an edge enum. A host may also have an untagged route.
pub trait EdgeKind {
    const PORTS: &'static [EdgeVariant];
    const DEFAULT: Option<&'static EdgeVariant> = None;
    const DEFAULT_PORT: Option<&'static str> = match Self::DEFAULT {
        Some(kind) => Some(kind.name),
        None => None,
    };
    const OPTIONAL: bool = false;
    const ALLOWS_CUSTOM: bool = false;

    fn variant(&self) -> Option<&'static EdgeVariant>;
    fn port(&self) -> Option<&'static str> {
        self.variant().map(|kind| kind.name)
    }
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

/// Directed connection. Parallel edges remain distinct unless a rule forbids them.
pub trait Edge {
    const FROM: &'static str;
    const TO: &'static str;
    const PORT: Option<&'static str> = None;
    const PORTS: &'static [EdgeVariant] = &[];
    const DEFAULT_PORT: Option<&'static str> = None;
    const KIND_REQUIRED: bool = false;
    const ALLOWS_CUSTOM: bool = false;
    const IMPLICIT: Option<&'static EdgeVariant> = None;

    fn source_id(&self) -> &str;
    fn target_id(&self) -> &str;

    fn variant(&self) -> Option<&'static EdgeVariant> {
        None
    }
    fn port(&self) -> Option<&'static str> {
        self.variant().map(|kind| kind.name)
    }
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
