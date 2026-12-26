use crate::{Kind, Requirement};

/// Static vocabulary of a node enum.
pub trait NodeKind {
    const KINDS: &'static [Kind];
    fn kind_name(&self) -> &'static str;
}

/// A vertex with a stable external identifier.
pub trait Node {
    const ID: &'static str;
    /// None for a flattened, externally tagged enum.
    const ACTION: Option<&'static str>;
    const KINDS: &'static [Kind];
    fn kind_name(&self) -> &'static str;
    const REQUIRES: Option<&'static str> = None;

    fn id(&self) -> &str;

    fn requirement(&self) -> Option<&Requirement> {
        None
    }
}
