use serde::Serialize;
use std::{error::Error, ops::Range};

#[derive(Debug, Serialize)]
struct Conflict {
    path: Box<str>,
    span: Option<[usize; 2]>,
}

/// Only diagnostics leave the host. A source location is a pair of UTF-8 byte offsets.
#[derive(Debug, Serialize, thiserror::Error)]
#[error("{document}: {path}: {message}")]
pub(crate) struct Diagnostic {
    document: Box<str>,
    path: Box<str>,
    message: Box<str>,
    span: Option<[usize; 2]>,
    route: Vec<[usize; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    conflict: Option<Box<Conflict>>,
    #[serde(skip)]
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl Diagnostic {
    /// Describe a failure at the given field or the document root.
    pub fn new(document: &str, path: &str, message: impl Into<Box<str>>) -> Self {
        Self {
            document: document.into(),
            path: if matches!(path, "" | "." | "?") {
                "$"
            } else {
                path
            }
            .into(),
            message: message.into(),
            span: None,
            route: Vec::new(),
            conflict: None,
            source: None,
        }
    }

    /// Keep the original cause while exposing its message and location to the caller.
    pub fn caused_by(
        document: &str,
        path: &str,
        error: impl Error + Send + Sync + 'static,
    ) -> Self {
        let mut diagnostic = Self::new(document, path, error.to_string());
        diagnostic.source = Some(Box::new(error));
        diagnostic
    }

    /// Report a graph rule failure for typed data without source text.
    pub fn rule(document: &str, error: graaf::Violation) -> Self {
        let mut diagnostic = Self::new(document, &error.path, error.message.as_str());
        diagnostic.conflict = error.conflict().map(|path| {
            Box::new(Conflict {
                path: path.into(),
                span: None,
            })
        });
        diagnostic.source = Some(Box::new(error));
        diagnostic
    }

    /// Preserve the field, byte ranges and counterexample from a document error.
    pub fn syntax(document: &str, error: graaf::Error) -> Self {
        let span = |range: Range<usize>| [range.start, range.end];
        let description = error.to_string();
        let prefix = format!("{document}: {}: ", error.path());
        let message = description.strip_prefix(&prefix).unwrap_or(&description);
        let mut diagnostic = Self::new(document, error.path(), message);
        diagnostic.span = Some(span(error.span()));
        diagnostic.conflict = error.conflict().map(|(path, range)| {
            Box::new(Conflict {
                path: path.into(),
                span: Some(span(range)),
            })
        });
        diagnostic.route = error.route().iter().cloned().map(span).collect();
        diagnostic.source = Some(Box::new(error));
        diagnostic
    }
}
