use crate::{Kind, Outcomes, Violation};
use serde::Serialize;

/// What a named connection contributes to a graph.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeRole {
    /// Structural only. Never an execution transition.
    Relation,
    /// An execution transition without its own fact.
    Route,
    /// A named result that can be required.
    Outcome,
}

/// Shape of the value supplied with a node or edge kind.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Payload {
    /// A bare name such as `Station` or `-calls->`.
    Unit,
    /// One value in parentheses, as in `File("lib.rs")`.
    Newtype,
    /// Named fields in braces, as in `-declares { line: 3 }->`.
    Record,
}

/// One enum variant. Empty endpoint lists allow any kind on that side.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Serialize)]
pub struct EdgeVariant {
    /// Name written on the arrow, for example `declares`.
    pub name: &'static str,
    /// Serialized enum tag, which can differ from [`Self::name`].
    pub field: &'static str,
    /// Help text from the Rust variant’s documentation, if present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<&'static str>,
    /// Whether the edge describes a relation, route or outcome.
    pub role: EdgeRole,
    /// Shape of the data written on this arrow.
    pub payload: Payload,
    /// Allowed source node kinds. An empty slice accepts any kind.
    pub from: &'static [&'static str],
    /// Allowed target node kinds. An empty slice accepts any kind.
    pub to: &'static [&'static str],
    /// Whether the arrow has no data. Equivalent to `payload == Payload::Unit`.
    pub unit: bool,
    /// Compatibility flag set for both relations and routes. Use [`Self::role`]
    /// to tell whether the edge can be followed at execution time.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub route_only: bool,
}

impl EdgeVariant {
    /// Describe a named arrow and which node kinds it can connect.
    ///
    /// Use the Graaf name for `name` and the Serde tag for `field`. Endpoint
    /// lists contain Graaf kind names. Leave either list empty to allow all
    /// node kinds at that end.
    #[must_use]
    pub const fn new(
        name: &'static str,
        field: &'static str,
        role: EdgeRole,
        payload: Payload,
        from: &'static [&'static str],
        to: &'static [&'static str],
    ) -> Self {
        Self {
            name,
            field,
            description: None,
            role,
            payload,
            from,
            to,
            unit: matches!(payload, Payload::Unit),
            route_only: !matches!(role, EdgeRole::Outcome),
        }
    }

    /// Attach help text to this variant, or clear it with `None`.
    #[must_use]
    pub const fn described(mut self, description: Option<&'static str>) -> Self {
        self.description = description;
        self
    }

    /// Return whether a node of kind `target` may receive this edge.
    #[must_use]
    pub fn accepts_target(&self, target: &str) -> bool {
        self.to.is_empty() || self.to.contains(&target)
    }

    /// Return whether `source.name -> target` can express this arrow.
    /// Only routes and outcomes without a payload support that spelling.
    #[must_use]
    pub fn supports_dot(&self) -> bool {
        self.unit && self.role != EdgeRole::Relation
    }

    /// Return whether a node of kind `source` may send this edge.
    #[must_use]
    pub fn accepts_source(&self, source: &str) -> bool {
        self.from.is_empty() || self.from.contains(&source)
    }

    /// Check the node kinds at both ends of this arrow.
    ///
    /// Pass the field name to use in a diagnostic, such as `"relation"`.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{EdgeRole, EdgeVariant, Payload};
    ///
    /// let declares = EdgeVariant::new(
    ///     "declares", "Declares", EdgeRole::Relation, Payload::Record,
    ///     &["File"], &["Symbol"],
    /// );
    /// assert!(declares.accepts_source("File"));
    /// assert!(declares.check("File", "Symbol", "relation").is_ok());
    /// let error = declares.check("Symbol", "File", "relation").unwrap_err();
    /// assert_eq!(error.path, "relation");
    /// ```
    ///
    /// # Errors
    ///
    /// Return a [`Violation`] at `field` if either kind is disallowed.
    pub fn check(&self, source: &str, target: &str, field: &str) -> Result<(), Violation> {
        if self.accepts_source(source) && self.accepts_target(target) {
            return Ok(());
        }
        let describe = |kinds: &[&str]| {
            if kinds.is_empty() {
                "any".to_owned()
            } else {
                kinds.join(" | ")
            }
        };
        Err(Violation::at(
            crate::Segment::path(&[crate::Segment::Field(field)]),
            format!(
                "'{}' requires {} -> {}, found {source} -> {target}",
                self.name,
                describe(self.from),
                describe(self.to)
            ),
        ))
    }

    pub(crate) fn outcomes(&self) -> Outcomes {
        match self.role {
            EdgeRole::Relation => Outcomes::AnyOf(&[]),
            EdgeRole::Route => Outcomes::Unknown,
            EdgeRole::Outcome => Outcomes::One(self.name),
        }
    }

    pub(crate) const fn check_kinds(&self, nodes: &[Kind]) {
        check_names(self.from, nodes);
        check_names(self.to, nodes);
    }
}

// This runs during const evaluation of the derived graph schema.
const fn check_names(mut names: &[&str], nodes: &[Kind]) {
    while let [name, remaining @ ..] = names {
        let mut available = nodes;
        loop {
            let [kind, rest @ ..] = available else {
                panic!("unknown node kind in edge endpoint constraint");
            };
            if same(kind.name.as_bytes(), name.as_bytes()) {
                break;
            }
            available = rest;
        }
        names = remaining;
    }
}

const fn same(mut a: &[u8], mut b: &[u8]) -> bool {
    while let ([x, xs @ ..], [y, ys @ ..]) = (a, b) {
        if *x != *y {
            return false;
        }
        a = xs;
        b = ys;
    }
    a.is_empty() && b.is_empty()
}
