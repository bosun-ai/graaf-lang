//! Source boundaries used by the document editor.
use std::ops::Range;

/// The graph body and arrow tokens in source order. Endpoints are in the field map.
#[derive(Debug, Default)]
pub struct Syntax {
    pub body: Range<usize>,
    pub arrows: Vec<Range<usize>>,
}
