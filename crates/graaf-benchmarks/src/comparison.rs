use crate::{Error, SourceMap, de::Document, parser, peg};
use graaf::{Checked, GraphSchema};
use serde::Deserialize;

/// Opaque so the harness can measure document construction and destruction.
pub struct Parsed<'s>(Document<'s>);

/// Both readers return the same document representation.
#[derive(Clone, Copy, Debug)]
pub enum Reader {
    /// The same handwritten parser used by the Graaf reader.
    Handwritten,
    /// The Pest grammar used as a comparison.
    Pest,
}

impl Reader {
    /// Readers in the order used by the benchmark harness.
    pub const ALL: [Self; 2] = [Self::Handwritten, Self::Pest];

    /// Return the short label used in reports.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Handwritten => "handwritten",
            Self::Pest => "pest",
        }
    }

    /// Construct a schema-aware document before typed decoding.
    ///
    /// # Errors
    /// Reports syntax errors and unknown schema vocabulary.
    pub fn parse<G: GraphSchema>(self, source: &str) -> Result<Parsed<'_>, Error> {
        match self {
            Self::Handwritten => parser::parse::<false, false, false, _>(source, &G::SCHEMA)
                .map(|(doc, _, _)| doc)
                .map_err(|error| {
                    // Match Graaf's lazy recovery of field paths on syntax errors.
                    parser::parse::<true, true, false, _>(source, &G::SCHEMA)
                        .err()
                        .unwrap_or(error)
                }),
            Self::Pest => peg::parse(source, &G::SCHEMA),
        }
        .map(Parsed)
    }

    /// Read, deserialize and check an in-memory benchmark fixture.
    ///
    /// # Errors
    /// Reports syntax, schema or graph failures on the input.
    pub fn checked<'s, G: GraphSchema + Deserialize<'s>>(
        self,
        source: &'s str,
    ) -> Result<Checked<G>, Error> {
        let Parsed(doc) = self.parse::<G>(source)?;
        let value: G =
            serde_path_to_error::deserialize(doc.deserializer(&G::SCHEMA)).map_err(|error| {
                let path = error.path().to_string();
                error.into_inner().at(&path)
            })?;
        Checked::new(value)
            .map_err(|error| Error::rule(error, G::SCHEMA.edges, &SourceMap::new(), source.len()))
    }
}
