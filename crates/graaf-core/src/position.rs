//! Positions refer to one checked graph in declaration order. Re-resolve
//! persistent IDs after editing the graph or changing its schema.

/// A vertex position in a checked graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct NodeIndex(pub(crate) u32);

impl NodeIndex {
    /// Return the zero-based position in the graph’s node slice.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// An original connection position, including parallel edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct EdgeIndex(pub(crate) u32);

impl EdgeIndex {
    /// Return the zero-based position in the original edge slice.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// The neighbor and original edge reached in a traversal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Link {
    /// The neighboring node. For an incoming link this is the source.
    pub node: NodeIndex,
    /// The connecting edge in declaration order, even during reverse traversal.
    pub edge: EdgeIndex,
}
