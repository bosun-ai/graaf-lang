//! Source boundaries used by the document editor.
use graaf_schema::Declaration;
use std::ops::Range;

/// The graph body, arrow tokens and record keys in source order.
/// Endpoint and value ranges are in the field map.
#[derive(Debug, Default)]
pub struct Syntax {
    /// Byte range inside the graph braces, excluding the braces themselves.
    pub body: Range<usize>,
    /// One byte range per arrow, including any kind and payload on the arrow.
    pub arrows: Vec<Range<usize>>,
    /// Start of each top-level declaration or connection chain, in source order.
    pub statements: Vec<usize>,
    /// Quoted keys and string values, including their delimiters.
    pub strings: Vec<Range<usize>>,
    /// Comment ranges in source order, including their opening markers.
    pub comments: Vec<Range<usize>>,
    pub(crate) groups: Vec<(usize, Range<usize>)>,
    pub(crate) declarations: Vec<(usize, &'static Declaration)>,
    pub(crate) keys: Vec<(usize, Range<usize>)>,
}

impl Syntax {
    /// Locate a short declaration group's name from its opening brace.
    /// Comments or whitespace can separate the two.
    #[must_use]
    pub fn group_key(&self, brace: usize) -> Option<Range<usize>> {
        key_at(&self.groups, brace)
    }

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
        key_at(&self.keys, value_start).or_else(|| self.group_key(value_start))
    }
}

fn key_at(keys: &[(usize, Range<usize>)], start: usize) -> Option<Range<usize>> {
    let i = keys.binary_search_by_key(&start, |(at, _)| *at).ok()?;
    Some(keys[i].1.clone())
}
