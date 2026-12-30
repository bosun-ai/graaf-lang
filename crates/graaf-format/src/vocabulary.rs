//! The parser reads both derived and document-defined names by reference.
use super::{Error, de, parser::Expected};
use graaf_schema::{EdgeRole, EdgeVariant, Kind, Payload, Schema};

pub(super) trait Tag {
    fn name(&self) -> &str;
    fn field(&self) -> &str {
        self.name()
    }
    fn payload(&self) -> Payload;
    fn supports_dot(&self) -> bool {
        false
    }
}

pub(super) trait Vocabulary {
    type Kind: Tag;
    type Arrow: Tag;
    type Node<'s>;
    type Edge<'s>
    where
        Self: 's;

    // Finish one row while its source locations are available. Runtime schemas
    // can release temporary JSON objects before parsing the next row.
    fn node<'s>(&'s self, row: de::Node<'s, Self::Kind>) -> Result<Self::Node<'s>, Error>;
    fn edge<'s>(&'s self, row: de::Edge<'s, Self::Arrow>) -> Result<Self::Edge<'s>, Error>;
    fn node_names<'s>(row: &Self::Node<'s>) -> (&'s str, &'s str);

    fn layout(&self) -> &Schema;
    fn name(&self) -> &str;
    fn kind(&self, name: &str) -> Option<&Self::Kind>;
    fn arrow(&self, name: &str) -> Option<&Self::Arrow>;
    fn choices<'s>(&'s self, source: Option<&str>, expected: Expected<'s>) -> Expected<'s>;
    fn accepts(&self, arrow: &Self::Arrow, source: Option<&str>, target: &str) -> bool;
}

impl Tag for Kind {
    fn name(&self) -> &str {
        self.name
    }
    fn field(&self) -> &str {
        self.field
    }
    fn payload(&self) -> Payload {
        self.payload
    }
}

impl Tag for EdgeVariant {
    fn name(&self) -> &str {
        self.name
    }
    fn field(&self) -> &str {
        self.field
    }
    fn payload(&self) -> Payload {
        self.payload
    }
    fn supports_dot(&self) -> bool {
        self.supports_dot()
    }
}

impl Vocabulary for Schema {
    type Kind = Kind;
    type Arrow = EdgeVariant;
    type Node<'s> = de::Node<'s>;
    type Edge<'s> = de::Edge<'s>;

    fn node<'s>(&'s self, row: de::Node<'s>) -> Result<Self::Node<'s>, Error> {
        Ok(row)
    }

    fn edge<'s>(&'s self, row: de::Edge<'s>) -> Result<Self::Edge<'s>, Error> {
        Ok(row)
    }

    fn node_names<'s>(row: &Self::Node<'s>) -> (&'s str, &'s str) {
        (row.id, row.kind.name)
    }

    fn layout(&self) -> &Schema {
        self
    }
    fn name(&self) -> &str {
        self.name
    }

    fn kind(&self, name: &str) -> Option<&Kind> {
        self.kinds.iter().find(|k| k.name == name)
    }

    fn arrow(&self, name: &str) -> Option<&EdgeVariant> {
        self.ports.iter().find(|k| k.name == name)
    }

    fn choices<'s>(&'s self, source: Option<&str>, expected: Expected<'s>) -> Expected<'s> {
        let choices = self.suggest_edges(source, None);
        match expected {
            Expected::Port
                if self
                    .ports
                    .iter()
                    .any(|e| !e.supports_dot() || !e.from.is_empty()) =>
            {
                Expected::EdgeKind(
                    choices
                        .filter(|e| e.supports_dot())
                        .map(|e| e.name)
                        .collect(),
                )
            }
            Expected::EdgeKind(_) => Expected::EdgeKind(choices.map(|e| e.name).collect()),
            Expected::Outcome if self.ports.iter().any(|e| !e.from.is_empty()) => {
                Expected::Outcomes(
                    choices
                        .filter(|e| e.role == EdgeRole::Outcome)
                        .map(|e| e.name)
                        .collect(),
                )
            }
            _ => expected,
        }
    }

    fn accepts(&self, arrow: &EdgeVariant, source: Option<&str>, target: &str) -> bool {
        source.is_none_or(|k| arrow.accepts_source(k)) && arrow.accepts_target(target)
    }
}
