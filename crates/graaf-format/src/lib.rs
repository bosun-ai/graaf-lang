//! Graaf text codec. The schema describes graph syntax, and Serde decodes the data.
mod parser;
mod print;

use graaf_core::Checked;
use graaf_schema::GraphSchema;
use serde::de::DeserializeOwned;
use std::{collections::HashMap, fmt, ops::Range};

pub use parser::{Expected, expected};
pub use print::to_string;

/// A byte range in the source and an actionable diagnostic.
#[derive(Debug)]
pub struct Error {
    span: Range<usize>,
    message: String,
}

impl Error {
    fn new(span: Range<usize>, message: impl Into<String>) -> Self {
        Self {
            span,
            message: message.into(),
        }
    }

    /// Byte offsets, with an exclusive end. Empty for output errors or EOF.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.message.fmt(f)
    }
}

impl std::error::Error for Error {}

/// Source locations for diagnostics emitted by the host after parsing.
pub type SourceMap = HashMap<String, Range<usize>>;

/// Load a typed graph, verifying its declared topology before returning.
///
/// # Errors
/// Returns a diagnostic on malformed syntax, incompatible data or violated graph rules.
pub fn from_str<G: GraphSchema + DeserializeOwned>(source: &str) -> Result<Checked<G>, Error> {
    decode::<G, false>(source).map(|(graph, _)| graph)
}

/// Load a typed graph with paths in the Serde representation for host diagnostics.
///
/// # Errors
/// As for [`from_str`].
pub fn from_str_with_spans<G: GraphSchema + DeserializeOwned>(
    source: &str,
) -> Result<(Checked<G>, SourceMap), Error> {
    decode::<G, true>(source)
}

fn decode<G: GraphSchema + DeserializeOwned, const MAP: bool>(
    source: &str,
) -> Result<(Checked<G>, SourceMap), Error> {
    let (value, mut spans) = parser::parse::<MAP>(source, &G::SCHEMA)?;
    let mut locate = |path: &str| {
        if !MAP {
            // Recover locations only on a data or topology error. Never invoke
            // the host's deserializer or edge rules twice.
            if let Ok((_, locations)) = parser::parse::<true>(source, &G::SCHEMA) {
                spans = locations;
            }
        }
        let mut candidate = path;
        loop {
            if let Some(span) = spans.get(candidate) {
                return span.clone();
            }
            let Some(i) = candidate.rfind(['.', '[']) else {
                return 0..source.len();
            };
            candidate = &candidate[..i];
        }
    };
    let graph: G = serde_path_to_error::deserialize(value)
        .map_err(|e| Error::new(locate(&e.path().to_string()), e.to_string()))?;
    let checked = Checked::new(graph).map_err(|e| Error::new(locate(&e.path), e.to_string()))?;
    Ok((checked, spans))
}
