use thiserror::Error;

/// Resolution failures a host may translate into domain-specific diagnostics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NodeIssue {
    Duplicate,
    MissingEntry,
    MissingSource,
    MissingTarget,
    Unreachable,
}

/// A graph rule that failed, with its path in the Serde representation.
#[derive(Debug, Error, PartialEq, Eq)]
#[error("{path}: {message}")]
pub struct Violation {
    pub path: String,
    pub message: String,
    route: Vec<u32>,
    conflict: Option<Box<str>>,
    node: Option<(NodeIssue, Box<str>)>,
}

impl Violation {
    /// Describe a rule failure at a field or at the graph root.
    pub fn at(path: impl Into<String>, message: impl Into<String>) -> Self {
        let path = path.into();
        Self {
            path: if path.is_empty() { "$".into() } else { path },
            message: message.into(),
            route: Vec::new(),
            conflict: None,
            node: None,
        }
    }

    /// Construct a typed resolution diagnostic for a named node.
    pub fn node(path: impl Into<String>, issue: NodeIssue, id: &str) -> Self {
        let problem = match issue {
            NodeIssue::MissingEntry => "unknown entry",
            NodeIssue::MissingSource | NodeIssue::MissingTarget => "unknown node",
            NodeIssue::Duplicate => "duplicate node",
            NodeIssue::Unreachable => "unreachable node",
        };
        let mut failure = Self::at(path, format!("{problem} '{id}'"));
        failure.node = Some((issue, id.into()));
        failure
    }

    /// The failing role and ID, without recovering names from the message.
    #[must_use]
    pub fn node_issue(&self) -> Option<(NodeIssue, &str)> {
        self.node.as_ref().map(|(issue, id)| (*issue, id.as_ref()))
    }

    /// Qualify a relative diagnostic with its containing graph element.
    #[must_use]
    pub fn under(mut self, parent: String) -> Self {
        let qualify = |child: &str| {
            if child.starts_with('[') {
                format!("{parent}{child}")
            } else {
                format!("{parent}.{child}")
            }
        };
        if let Some(first) = self.conflict.take() {
            self.conflict = Some(qualify(&first).into());
        }
        self.path = if self.path == "$" {
            parent
        } else {
            qualify(&self.path)
        };
        self
    }

    /// Identify the first occurrence of a repeated graph identity.
    #[must_use]
    pub fn with_conflict(mut self, first: impl Into<Box<str>>) -> Self {
        self.conflict = Some(first.into());
        self
    }

    /// The field path of the original occurrence, if this is a conflict.
    #[must_use]
    pub fn conflict(&self) -> Option<&str> {
        self.conflict.as_deref()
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
