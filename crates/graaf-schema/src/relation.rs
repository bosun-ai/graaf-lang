use crate::{Kind, Outcomes, Violation};
use serde::Serialize;

/// What a named connection contributes to a graph.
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

/// Syntax of the data between the relationship name and arrowhead.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Payload {
    Unit,
    Newtype,
    Record,
}

/// One enum variant. Empty endpoint lists allow any kind on that side.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct EdgeVariant {
    pub name: &'static str,
    pub field: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<&'static str>,
    pub role: EdgeRole,
    pub payload: Payload,
    pub from: &'static [&'static str],
    pub to: &'static [&'static str],
    /// Compatibility with editors that use the original port vocabulary.
    pub unit: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub route_only: bool,
}

impl EdgeVariant {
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

    #[must_use]
    pub const fn described(mut self, description: Option<&'static str>) -> Self {
        self.description = description;
        self
    }

    #[must_use]
    pub fn accepts_target(&self, target: &str) -> bool {
        self.to.is_empty() || self.to.contains(&target)
    }

    #[must_use]
    pub fn supports_dot(&self) -> bool {
        self.unit && self.role != EdgeRole::Relation
    }

    #[must_use]
    pub fn accepts_source(&self, source: &str) -> bool {
        self.from.is_empty() || self.from.contains(&source)
    }

    /// # Errors
    /// The actual types must match both ends of this relationship.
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
