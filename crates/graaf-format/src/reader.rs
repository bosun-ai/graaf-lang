use crate::{Error, SourceMap, parser};
use graaf_core::Checked;
use graaf_schema::GraphSchema;
use serde::{Deserialize, de::DeserializeOwned};
use std::path::Path;

/// Read a UTF-8 file and check it against the graph schema.
///
/// The result owns its data because the file buffer is dropped after
/// reading. Use [`from_str_at`] if you already have the text.
///
/// # Examples
///
/// This uses the `Map` type from [`from_str`](crate::from_str).
///
/// ```no_run
/// # #[derive(graaf::GraphSchema, serde::Deserialize)]
/// # struct Map { #[graaf(nodes)] stops: Vec<Stop>, #[graaf(edges)] routes: Vec<Route> }
/// # #[derive(graaf::Node, serde::Deserialize)]
/// # struct Stop { #[graaf(id)] id: String, #[graaf(kind)] kind: Place }
/// # #[derive(graaf::NodeKind, serde::Deserialize)]
/// # enum Place { Park, Pier }
/// # #[derive(graaf::Edge, serde::Deserialize)]
/// # struct Route { #[graaf(from)] from: String, #[graaf(to)] to: String }
///
/// let map = graaf::from_file::<Map>("city.graaf")?;
/// println!("{} stops", map.graph().stops.len());
/// # Ok::<(), graaf::Error>(())
/// ```
///
/// # Errors
///
/// Return an [`Error`] with the file path if opening, reading, decoding
/// or checking the document fails.
pub fn from_file<G: GraphSchema + DeserializeOwned>(
    path: impl AsRef<Path>,
) -> Result<Checked<G>, Error> {
    let path = path.as_ref();
    from_str_at(path, &read_source(path)?)
}

pub(super) fn read_source(path: &Path) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(|e| Error::caused_by(0..0, e).in_document(path))
}

/// Read a named string and keep its path in diagnostics.
///
/// `path` labels the input. This function performs no file I/O. Like
/// [`from_str`], it can borrow identifiers from `source`.
///
/// # Examples
///
/// This uses the `Map` type from [`from_str`](crate::from_str).
///
/// ```
/// # #[derive(graaf::GraphSchema, serde::Deserialize)]
/// # struct Map { #[graaf(nodes)] stops: Vec<Stop>, #[graaf(edges)] routes: Vec<Route> }
/// # #[derive(graaf::Node, serde::Deserialize)]
/// # struct Stop { #[graaf(id)] id: String, #[graaf(kind)] kind: Place }
/// # #[derive(graaf::NodeKind, serde::Deserialize)]
/// # enum Place { Park, Pier }
/// # #[derive(graaf::Edge, serde::Deserialize)]
/// # struct Route { #[graaf(from)] from: String, #[graaf(to)] to: String }
///
/// let source = "Map { lake: Park lake -> missing }";
/// let Err(error) = graaf::from_str_at::<Map>("city.graaf", source) else {
///     panic!("expected a missing target");
/// };
/// assert_eq!(error.document(), std::path::Path::new("city.graaf"));
/// assert_eq!(error.path(), "routes[0].to");
/// assert_eq!(&source[error.span()], "missing");
/// ```
///
/// # Errors
///
/// Return the same errors as [`from_str`], with the supplied path.
pub fn from_str_at<'s, G: GraphSchema + Deserialize<'s>>(
    path: impl AsRef<Path>,
    source: &'s str,
) -> Result<Checked<G>, Error> {
    from_str(source).map_err(|e| e.in_document(path.as_ref()))
}

/// Read a Graaf document and check its graph rules.
///
/// Derive `GraphSchema` and `Deserialize` on the document type. Use owned
/// fields for payloads and metadata. Entry IDs, node IDs and endpoints
/// can borrow from `source`. Use [`from_str_at`] to give the input a name.
///
/// # Examples
///
/// ```
/// use graaf::{Edge, GraphSchema, Node, NodeKind};
/// use serde::Deserialize;
///
/// #[derive(GraphSchema, Deserialize)]
/// struct Map {
///     #[graaf(nodes)] stops: Vec<Stop>,
///     #[graaf(edges)] routes: Vec<Route>,
/// }
///
/// #[derive(Node, Deserialize)]
/// struct Stop {
///     #[graaf(id)] id: String,
///     #[graaf(kind)] kind: Place,
/// }
///
/// #[derive(NodeKind, Deserialize)]
/// enum Place { Park, Pier }
///
/// #[derive(Edge, Deserialize)]
/// struct Route {
///     #[graaf(from)] from: String,
///     #[graaf(to)] to: String,
/// }
///
/// let source = "Map { lake: Park dock: Pier lake -> dock }";
/// let map = graaf::from_str::<Map>(source)?;
/// let (target, _) = map.outgoing(0).next().unwrap();
/// assert_eq!(map.graph().stops[target].id, "dock");
/// # Ok::<(), graaf::Error>(())
/// ```
///
/// # Errors
///
/// Return an [`Error`] for malformed syntax, incompatible data, unresolved
/// IDs or a failed graph rule. The document name is `<memory>`.
pub fn from_str<'s, G: GraphSchema + Deserialize<'s>>(
    source: &'s str,
) -> Result<Checked<G>, Error> {
    decode::<G, _, false, false>(source, Checked::new).map(|(graph, _, _)| graph)
}

/// Read a document and map its serialized field paths to source ranges.
///
/// Use [`from_str`] if you only need locations when reading fails.
/// Each range refers to UTF-8 bytes in the original `source`. Rebuild the
/// map after an edit. Build paths with [`crate::Segment`] for dynamic keys.
///
/// # Examples
///
/// This uses the `Map` type from [`from_str`](crate::from_str).
///
/// ```
/// # #[derive(graaf::GraphSchema, serde::Deserialize)]
/// # struct Map { #[graaf(nodes)] stops: Vec<Stop>, #[graaf(edges)] routes: Vec<Route> }
/// # #[derive(graaf::Node, serde::Deserialize)]
/// # struct Stop { #[graaf(id)] id: String, #[graaf(kind)] kind: Place }
/// # #[derive(graaf::NodeKind, serde::Deserialize)]
/// # enum Place { Park, Pier }
/// # #[derive(graaf::Edge, serde::Deserialize)]
/// # struct Route { #[graaf(from)] from: String, #[graaf(to)] to: String }
///
/// let source = "Map { lake: Park dock: Pier lake -> dock }";
/// let (_, spans) = graaf::from_str_with_spans::<Map>(source)?;
/// assert_eq!(&source[spans["stops[1].id"].clone()], "dock");
/// assert_eq!(&source[spans["routes[0].from"].clone()], "lake");
/// # Ok::<(), graaf::Error>(())
/// ```
///
/// # Errors
///
/// Return the same errors as [`from_str`].
pub fn from_str_with_spans<'s, G: GraphSchema + Deserialize<'s>>(
    source: &'s str,
) -> Result<(Checked<G>, SourceMap), Error> {
    decode::<G, _, true, false>(source, Checked::new).map(|(graph, fields, _)| (graph, fields))
}

/// Read a checked graph and keep field ranges and syntax for editing.
///
/// The `syntax` feature exposes this function. Use the [`SourceMap`] to
/// locate values and [`crate::Syntax`] for keys, comments and arrows.
///
/// # Examples
///
/// This uses the `Map` type from [`from_str`](crate::from_str).
///
/// ```
/// # #[derive(graaf::GraphSchema, serde::Deserialize)]
/// # struct Map { #[graaf(nodes)] stops: Vec<Stop>, #[graaf(edges)] routes: Vec<Route> }
/// # #[derive(graaf::Node, serde::Deserialize)]
/// # struct Stop { #[graaf(id)] id: String, #[graaf(kind)] kind: Place }
/// # #[derive(graaf::NodeKind, serde::Deserialize)]
/// # enum Place { Park, Pier }
/// # #[derive(graaf::Edge, serde::Deserialize)]
/// # struct Route { #[graaf(from)] from: String, #[graaf(to)] to: String }
///
/// let source = "Map { lake: Park dock: Pier lake -> dock }";
/// let (_, _, syntax) = graaf_format::with_syntax::<Map>(source)?;
/// assert_eq!(&source[syntax.arrows[0].clone()], "->");
/// # Ok::<(), graaf::Error>(())
/// ```
///
/// # Errors
///
/// Return the same errors as [`from_str_with_spans`].
#[cfg(feature = "syntax")]
pub fn with_syntax<'s, G: GraphSchema + Deserialize<'s>>(
    source: &'s str,
) -> Result<(Checked<G>, SourceMap, crate::syntax::Syntax), Error> {
    decode::<G, _, true, true>(source, Checked::new)
}

pub(super) fn decode<
    's,
    G: GraphSchema + Deserialize<'s>,
    T,
    const MAP: bool,
    const SYNTAX: bool,
>(
    source: &'s str,
    check: impl FnOnce(G) -> Result<T, graaf_schema::Violation>,
) -> Result<(T, SourceMap, crate::syntax::Syntax), Error> {
    read::<_, _, _, MAP, SYNTAX>(
        source,
        &G::SCHEMA,
        |value| {
            serde_path_to_error::deserialize(value.deserializer(&G::SCHEMA)).map_err(|error| {
                let path = crate::field::path_for(error.path(), &G::SCHEMA.fields);
                error.into_inner().at(&path)
            })
        },
        check,
    )
}

// A schema builds its lookup tables while checking declarations. A graph
// builds adjacency instead. Both reuse the reader and its diagnostic replay.
pub(super) fn read<
    's,
    V: crate::decode::Decode,
    G: GraphSchema,
    T,
    const MAP: bool,
    const SYNTAX: bool,
>(
    source: &'s str,
    schema: &'s V,
    decode: impl FnOnce(crate::de::Document<'s, V>) -> Result<G, Error>,
    check: impl FnOnce(G) -> Result<T, graaf_schema::Violation>,
) -> Result<(T, SourceMap, crate::syntax::Syntax), Error> {
    let (value, mut spans, mut syntax) = parser::parse::<MAP, SYNTAX, false, _>(source, schema)
        .map_err(|error| {
            if MAP {
                error
            } else {
                parser::parse::<true, true, false, _>(source, schema)
                    .err()
                    .unwrap_or(error)
            }
        })?;
    let mut locations = |keys: bool| {
        // Recover locations only on error. Never invoke the host's deserializer
        // or graph rules twice.
        if !MAP {
            let (_, fields, tokens) = parser::parse::<true, true, false, _>(source, schema)?;
            spans = fields;
            syntax = tokens;
        } else if keys && !SYNTAX {
            syntax = parser::parse::<false, true, false, _>(source, schema)?.2;
        }
        Ok::<_, Error>(())
    };
    let graph = match decode(value) {
        Ok(graph) => graph,
        Err(error) => {
            locations(true)?;
            return Err(error.locate(source, &spans, &syntax));
        }
    };
    match check(graph) {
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
