use thiserror::Error;

/// A graph rule that failed, with its path in the Serde representation.
#[derive(Debug, Error, PartialEq, Eq)]
#[error("{path}: {message}")]
pub struct Violation {
    pub path: String,
    pub message: String,
    route: Vec<u32>,
}

impl Violation {
    /// Describe a rule failure at a field or at the graph root.
    pub fn at(path: impl Into<String>, message: impl Into<String>) -> Self {
        let path = path.into();
        Self {
            path: if path.is_empty() { "$".into() } else { path },
            message: message.into(),
            route: Vec::new(),
        }
    }

    /// Qualify a relative diagnostic with its containing graph element.
    #[must_use]
    pub fn under(mut self, parent: String) -> Self {
        self.path = if self.path == "$" {
            parent
        } else {
            format!("{parent}.{}", self.path)
        };
        self
    }

    /// Attach original edge indices for a counterexample in traversal order.
    #[must_use]
    pub fn with_route(mut self, route: Vec<u32>) -> Self {
        self.route = route;
        self
    }

    /// Original edge positions in the counterexample, if any.
    #[must_use]
    pub fn route(&self) -> &[u32] {
        &self.route
    }
}
