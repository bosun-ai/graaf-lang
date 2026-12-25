use crate::Kind;

/// Named outgoing routes encoded by an edge enum.
pub trait Ports {
    const PORTS: &'static [Kind];
    const DEFAULT_PORT: Option<&'static str> = None;
    fn port(&self) -> Option<&'static str>;
}

impl<T: Ports> Ports for Option<T> {
    const PORTS: &'static [Kind] = T::PORTS;
    const DEFAULT_PORT: Option<&'static str> = T::DEFAULT_PORT;

    fn port(&self) -> Option<&'static str> {
        self.as_ref().map_or(T::DEFAULT_PORT, T::port)
    }
}

/// Directed connection. Parallel edges remain distinct unless a rule forbids them.
pub trait Edge {
    const FROM: &'static str;
    const TO: &'static str;
    const PORT: Option<&'static str> = None;
    const PORTS: &'static [Kind] = &[];
    const DEFAULT_PORT: Option<&'static str> = None;

    fn source_id(&self) -> &str;
    fn target_id(&self) -> &str;

    fn port(&self) -> Option<&'static str> {
        None
    }
}

/// Actual source outcomes that can take a particular edge, in diagnostic order.
/// A routing label alone need not describe the result of the operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcomes {
    /// This edge is possible, but cannot prove a fact about its source.
    Unknown,
    /// Exactly one named port.
    One(&'static str),
    /// Multiple possible outcomes. An empty set disables the edge in this model.
    AnyOf(&'static [&'static str]),
}
