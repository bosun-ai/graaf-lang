//! Turn one parsed row into the representation selected by its schema.
use crate::{Error, de, parser::Expected};
use graaf_schema::{EdgeRole, SchemaInfo, Vocabulary};

pub(super) trait Decode: Vocabulary {
    type Node<'s>;
    type Edge<'s>
    where
        Self: 's;

    // Finish one row while its source locations are available. File schemas
    // can release temporary JSON objects before parsing the next row.
    fn node<'s>(&'s self, row: de::Node<'s, Self::Kind>) -> Result<Self::Node<'s>, Error>;
    fn edge<'s>(&'s self, row: de::Edge<'s, Self::Arrow>) -> Result<Self::Edge<'s>, Error>;
    fn node_names<'s>(row: &Self::Node<'s>) -> (&'s str, &'s str);

    fn layout(&self) -> &SchemaInfo;
    fn choices<'s>(&'s self, source: Option<&'s str>, expected: Expected<'s>) -> Expected<'s>;
}

impl Decode for SchemaInfo {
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

    fn layout(&self) -> &SchemaInfo {
        self
    }
    fn choices<'s>(&'s self, source: Option<&'s str>, expected: Expected<'s>) -> Expected<'s> {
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
            Expected::EdgeKind(_) => Expected::EdgeKind(self.edge_names(source, None).collect()),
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
}
