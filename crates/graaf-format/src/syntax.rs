//! Source boundaries used by the document editor.
use graaf_schema::Declaration;
use std::ops::Range;

/// The graph body, arrow tokens and record keys in source order.
/// Endpoint and value ranges are in the field map.
#[derive(Debug, Default)]
pub struct Syntax {
    pub body: Range<usize>,
    pub arrows: Vec<Range<usize>>,
    pub comments: Vec<Range<usize>>,
    pub(crate) declarations: Vec<(usize, &'static Declaration)>,
    pub(crate) keys: Vec<(usize, Range<usize>)>,
}

impl Syntax {
    /// Find a compact declaration by the byte position of its type token.
    #[must_use]
    pub fn declaration(&self, type_start: usize) -> Option<&'static Declaration> {
        let i = self
            .declarations
            .binary_search_by_key(&type_start, |(at, _)| *at)
            .ok()?;
        Some(self.declarations[i].1)
    }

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
