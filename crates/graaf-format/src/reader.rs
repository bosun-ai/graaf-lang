use crate::{Error, SourceMap, parser};
use graaf_core::Checked;
use graaf_schema::GraphSchema;
use serde::{Deserialize, de::DeserializeOwned};
use std::path::Path;

/// Load an owned graph and retain the file name on every error.
///
/// # Errors
/// Returns an error if reading or parsing the file fails.
pub fn from_file<G: GraphSchema + DeserializeOwned>(
    path: impl AsRef<Path>,
) -> Result<Checked<G>, Error> {
    let path = path.as_ref();
    let source =
        std::fs::read_to_string(path).map_err(|e| Error::caused_by(0..0, e).in_document(path))?;
    from_str_at(path, &source)
}

/// Borrow graph IDs from a named buffer, such as a file open in an editor.
///
/// # Errors
/// As for [`from_str`], with the supplied document name.
pub fn from_str_at<'s, G: GraphSchema + Deserialize<'s>>(
    path: impl AsRef<Path>,
    source: &'s str,
) -> Result<Checked<G>, Error> {
    from_str(source).map_err(|e| e.in_document(path.as_ref()))
}

/// Load a typed graph, verifying its declared topology before returning.
/// Entry IDs, node IDs and endpoints can borrow their text from `source`.
/// Use owned fields for payloads and metadata.
///
/// # Errors
/// Returns a diagnostic on malformed syntax, incompatible data or violated graph rules.
pub fn from_str<'s, G: GraphSchema + Deserialize<'s>>(
    source: &'s str,
) -> Result<Checked<G>, Error> {
    decode::<G, false, false>(source).map(|(graph, _, _)| graph)
}

/// Load a typed graph with paths in the Serde representation for host diagnostics.
///
/// # Errors
/// As for [`from_str`].
pub fn from_str_with_spans<'s, G: GraphSchema + Deserialize<'s>>(
    source: &'s str,
) -> Result<(Checked<G>, SourceMap), Error> {
    decode::<G, true, false>(source).map(|(graph, fields, _)| (graph, fields))
}

/// Read the source boundaries needed to edit one document.
///
/// # Errors
/// Returns the same diagnostics as [`from_str_with_spans`].
#[cfg(feature = "syntax")]
pub fn with_syntax<'s, G: GraphSchema + Deserialize<'s>>(
    source: &'s str,
) -> Result<(Checked<G>, SourceMap, crate::syntax::Syntax), Error> {
    decode::<G, true, true>(source)
}

fn decode<'s, G: GraphSchema + Deserialize<'s>, const MAP: bool, const SYNTAX: bool>(
    source: &'s str,
) -> Result<(Checked<G>, SourceMap, crate::syntax::Syntax), Error> {
    let (value, mut spans, mut syntax) =
        parser::parse::<MAP, SYNTAX>(source, &G::SCHEMA).map_err(|error| {
            if MAP {
                error
            } else {
                parser::parse::<true, false>(source, &G::SCHEMA)
                    .err()
                    .unwrap_or(error)
            }
        })?;
    let mut locations = |keys: bool| {
        // Recover locations only on error. Never invoke the host's deserializer
        // or graph rules twice.
        if !MAP {
            let (_, fields, tokens) = parser::parse::<true, true>(source, &G::SCHEMA)?;
            spans = fields;
            syntax = tokens;
        } else if keys && !SYNTAX {
            syntax = parser::parse::<false, true>(source, &G::SCHEMA)?.2;
        }
        Ok::<_, Error>(())
    };
    let graph: G = match serde_path_to_error::deserialize(value.deserializer(&G::SCHEMA)) {
        Ok(graph) => graph,
        Err(error) => {
            locations(true)?;
            let path = crate::field::path_for(error.path(), &G::SCHEMA.fields);
            return Err(error.into_inner().at(&path).locate(source, &spans, &syntax));
        }
    };
    match Checked::new(graph) {
        Ok(checked) => Ok((checked, spans, syntax)),
        Err(violation) => {
            locations(false)?;
            Err(Error::rule(
                violation,
                G::SCHEMA.edges,
                &spans,
                source.len(),
            ))
        }
    }
}
