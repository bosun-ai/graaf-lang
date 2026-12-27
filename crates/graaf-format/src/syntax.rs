//! Source boundaries used by the document editor.
use std::ops::Range;

/// The graph body, arrow tokens and record keys in source order.
/// Endpoint and value ranges are in the field map.
#[derive(Debug, Default)]
pub struct Syntax {
    pub body: Range<usize>,
    pub arrows: Vec<Range<usize>>,
    pub comments: Vec<Range<usize>>,
    pub(crate) keys: Vec<(usize, Range<usize>)>,
}

impl Syntax {
    /// Locate the key for a record value without copying paths or scanning trivia.
    #[must_use]
    pub fn key_for(&self, value_start: usize) -> Option<Range<usize>> {
        let i = self
            .keys
            .binary_search_by_key(&value_start, |(at, _)| *at)
            .ok()?;
        Some(self.keys[i].1.clone())
    }
}
