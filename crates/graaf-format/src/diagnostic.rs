use graaf_schema::Segment;
use graaf_schema::Segment::{Field, Index};
use graaf_schema::Violation;
use serde::de::{Expected, Unexpected};
use std::{collections::HashMap, fmt, ops::Range, path::Path};

/// Serialized field paths mapped to half-open UTF-8 byte ranges.
///
/// A key like `routes[0].to` refers to the first edge's target. A field
/// may span several tokens. Keep the original text to slice these ranges.
pub type SourceMap = HashMap<String, Range<usize>>;

/// A failure to read, check or write a Graaf document.
///
/// Display the error to show the document name, field path and explanation.
/// For an editor, highlight [`Self::span`] in the original input. Use
/// [`Self::conflict`] for the first occurrence of a duplicate and
/// [`Self::route`] for the arrows that led to a failed requirement.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct Error {
    details: Box<Diagnostic>,
}

#[derive(Debug, thiserror::Error)]
#[error("{document}: {path}: {message}", document = .document.display())]
struct Diagnostic {
    document: Box<Path>,
    path: Box<str>,
    span: Range<usize>,
    message: Box<str>,
    route: Box<[Range<usize>]>,
    conflict: Option<(Box<str>, Range<usize>)>,
    #[source]
    source: Option<Box<dyn std::error::Error + Send + Sync>>,
    scalar: Option<Box<str>>,
}

impl Error {
    pub(super) fn new(span: Range<usize>, message: impl Into<String>) -> Self {
        Self {
            details: Box::new(Diagnostic {
                document: Path::new("<memory>").into(),
                path: "$".into(),
                span,
                message: message.into().into_boxed_str(),
                route: Box::default(),
                conflict: None,
                source: None,
                scalar: None,
            }),
        }
    }

    pub(super) fn caused_by(
        span: Range<usize>,
        reason: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        Self::new(span, reason.to_string()).with_source(reason)
    }

    pub(super) fn with_source(
        mut self,
        reason: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        self.details.source = Some(Box::new(reason));
        self
    }

    /// Set the document name on an error from a host-owned buffer.
    ///
    /// An empty path keeps the previous name. This changes neither the
    /// serialized field path nor the source range.
    #[must_use]
    pub fn in_document(mut self, path: &Path) -> Self {
        if !path.as_os_str().is_empty() {
            self.details.document = path.into();
        }
        self
    }

    pub(super) fn at(mut self, path: &str) -> Self {
        if self.details.path.as_ref() == "$" && !matches!(path, "" | ".") {
            self.details.path = path.into();
        }
        self
    }

    pub(super) fn under(mut self, path: &str) -> Self {
        self.details.path = if self.details.path.as_ref() == "$" {
            path.into()
        } else if self.details.path.starts_with('[') {
            format!("{path}{}", self.details.path).into_boxed_str()
        } else {
            format!("{path}.{}", self.details.path).into_boxed_str()
        };
        self
    }

    pub(super) fn rule(violation: Violation, edges: &str, spans: &SourceMap, len: usize) -> Self {
        let mut error = Self::new(location(spans, &violation.path, len), &violation.message)
            .at(&violation.path);
        error.details.conflict = violation
            .conflict()
            .map(|path| (path.into(), location(spans, path, len)));
        error.details.route = violation
            .route()
            .iter()
            .filter_map(|index| {
                spans
                    .get(&Segment::path(&[Field(edges), Index(*index as usize)]))
                    .cloned()
            })
            .collect();
        error.with_source(violation)
    }

    pub(super) fn locate(
        mut self,
        source: &str,
        spans: &SourceMap,
        syntax: &crate::syntax::Syntax,
    ) -> Self {
        // Serde buffers flattened records before decoding them. It can report
        // only the parent path in that case. Narrow it only if the offending
        // literal uniquely identifies a field inside that record.
        let variant = self
            .details
            .message
            .strip_prefix("unknown variant `")
            .and_then(|tail| tail.split_once('`'))
            .map(|(name, _)| name);
        let scalar = self.details.scalar.take();
        if let Some(value) = scalar.as_deref().or(variant) {
            let parent = self.details.path.as_ref();
            let mut matching = spans.iter().filter(|(key, range)| {
                let child = if parent == "$" {
                    key.as_str() != "$"
                } else {
                    key.strip_prefix(parent)
                        .is_some_and(|suffix| suffix.starts_with(['.', '[']))
                };
                // A bare type also implies a required flag at this position.
                // Only its type member can be the unrecognized variant.
                child
                    && &source[(*range).clone()] == value
                    && (variant.is_none()
                        || syntax
                            .declaration(range.start)
                            .is_none_or(|fields| crate::Segment::Field(fields.ty).ends(key)))
            });
            if let Some((path, _)) = matching.next()
                && matching.next().is_none()
            {
                self.details.path = path.as_str().into();
            }
        }
        let message = self.details.message.as_ref();
        // Internally tagged records can reject a key after Serde has left
        // the member. Use the name only if the map confirms a direct child.
        let rejected = ["unknown field `", "duplicate field `"]
            .into_iter()
            .find_map(|prefix| {
                let (_, rest) = message.split_once(prefix)?;
                rest.split_once('`').map(|(key, _)| key)
            });
        if let Some(name) = rejected {
            let mut path = self.details.path.to_string();
            if !crate::Segment::Key(name).ends(&path) {
                crate::Segment::Key(name).push(&mut path);
                if spans.contains_key(&path) {
                    self.details.path = path.into_boxed_str();
                }
            }
        }
        let value = location(spans, &self.details.path, source.len());
        // Missing members belong to their record. If the record itself
        // has the wrong type, show its value just like any other literal.
        let key = rejected.is_some()
            || message.contains("invalid key `")
            || (source[value.clone()].starts_with('{') && !message.contains("invalid type: map"));
        self.details.span = if key {
            syntax.key_for(value.start).unwrap_or(value)
        } else {
            value
        };
        self
    }

    /// The caller-supplied document name, or `<memory>` for anonymous input.
    #[must_use]
    pub fn document(&self) -> &Path {
        &self.details.document
    }

    /// Serialized field path, with `$` for the whole graph.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.details.path
    }

    /// Byte offsets, with an exclusive end. Empty for output errors or EOF.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.details.span.clone()
    }

    /// Path and byte range of the first occurrence in a duplicate diagnostic.
    #[must_use]
    pub fn conflict(&self) -> Option<(&str, Range<usize>)> {
        self.details
            .conflict
            .as_ref()
            .map(|(path, span)| (path.as_ref(), span.clone()))
    }

    /// Source spans of the edges in the counterexample, in traversal order.
    #[must_use]
    pub fn route(&self) -> &[Range<usize>] {
        &self.details.route
    }
}

fn location(spans: &SourceMap, mut path: &str, len: usize) -> Range<usize> {
    loop {
        if let Some(span) = spans.get(path) {
            return span.clone();
        }
        let Some(i) = path.rfind(['.', '[']) else {
            return spans.get("$").cloned().unwrap_or(0..len);
        };
        path = &path[..i];
    }
}

impl serde::de::Error for Error {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self::new(0..0, message.to_string())
    }

    fn invalid_value(value: Unexpected<'_>, expected: &dyn Expected) -> Self {
        Self::unexpected("value", value, expected)
    }

    fn invalid_type(value: Unexpected<'_>, expected: &dyn Expected) -> Self {
        Self::unexpected("type", value, expected)
    }
}

impl Error {
    fn unexpected(kind: &str, value: Unexpected<'_>, expected: &dyn Expected) -> Self {
        let mut error = Self::new(
            0..0,
            format!("invalid {kind}: {value}, expected {expected}"),
        );
        error.details.scalar = match value {
            Unexpected::Unsigned(v) => Some(v.to_string().into()),
            Unexpected::Signed(v) => Some(v.to_string().into()),
            Unexpected::Bool(v) => Some(v.to_string().into()),
            Unexpected::Str(v) => Some(serde_json::Value::from(v).to_string().into()),
            _ => None,
        };
        error
    }
}
