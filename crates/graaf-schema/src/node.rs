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

    /// Every declared obligation. Existing single-fact implementations work unchanged.
    fn requirements(&self) -> &[Requirement] {
        self.requirement().map_or(&[], std::slice::from_ref)
    }

    /// The fact when a node has exactly one. Use `requirements()` to check all facts.
    fn requirement(&self) -> Option<&Requirement> {
        None
    }
}
