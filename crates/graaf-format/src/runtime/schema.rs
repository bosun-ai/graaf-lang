use super::{
    definition::{Definition, Kind, Relation, RelationKind, Shape},
    graph::{Edge, Graph, Node, Records},
    payload::reject_metadata,
};
use crate::{
    Error, Expected, de, parser,
    vocabulary::{Tag, Vocabulary},
};
use graaf_core::Checked;
use graaf_schema::{GraphSchema, Payload, Violation, is_identifier};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fmt, path::Path};

/// A checked schema that can read many documents without recompiling Rust.
///
/// Use [`Self::load`] for files and [`Self::from_str_at`] for editor buffers.
/// Serde also accepts the same graph as data. It checks every reference and
/// declaration before returning a schema.
#[derive(Debug, Serialize, Deserialize)]
#[serde(try_from = "Definition")]
#[cfg_attr(
    feature = "schemars",
    derive(schemars::JsonSchema),
    schemars(rename = "SchemaDefinition")
)]
pub struct Schema {
    #[serde(flatten)]
    definition: Definition,
    #[serde(skip)]
    kinds: HashMap<String, usize>,
    #[serde(skip)]
    arrows: HashMap<String, Endpoints>,
}

// Group targets by their source. Two declarations A -> B and C -> D must
// never imply A -> D. Store declaration positions for conflict diagnostics.
#[derive(Debug, PartialEq)]
pub(super) struct Endpoints {
    first: usize,
    targets: HashMap<String, HashMap<String, usize>>,
}

impl Endpoints {
    pub fn accepts(&self, source: Option<&str>, target: &str) -> bool {
        match source {
            Some(name) => self
                .targets
                .get(name)
                .is_some_and(|set| set.contains_key(target)),
            None => self.targets.values().any(|set| set.contains_key(target)),
        }
    }
}

impl Schema {
    /// Read and check a UTF-8 schema file. Keep the result to parse more than one graph.
    ///
    /// ```no_run
    /// let schema = graaf_format::runtime::Schema::load("map.schema.graaf")?;
    /// assert_eq!(schema.name(), "Map");
    /// # Ok::<(), graaf_format::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Return the file path and the reason the file could not be read or checked.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        let source = std::fs::read_to_string(path)
            .map_err(|e| Error::caused_by(0..0, e).in_document(path))?;
        Self::from_str_at(path, &source)
    }

    /// Check a `Schema { ... }` document held in memory. The path labels errors.
    ///
    /// # Errors
    ///
    /// Return the location of invalid syntax, references, names or conflicting declarations.
    pub fn from_str_at(path: impl AsRef<Path>, source: &str) -> Result<Self, Error> {
        let path = path.as_ref();
        let (graph, spans) =
            crate::from_str_with_spans::<Definition>(source).map_err(|e| e.in_document(path))?;
        Self::compile(graph).map_err(|e| {
            Error::rule(e, Definition::SCHEMA.edges, &spans, source.len()).in_document(path)
        })
    }

    /// Borrow the typed graph of declarations. To change it, clone the definition
    /// and check the new version with `Schema::try_from`.
    ///
    /// ```
    /// # use graaf_format::runtime::Schema;
    /// let map = Schema::from_str_at("map.schema.graaf", r#"Schema { name: "Map" Town: Unit }"#)?;
    /// let mut next = map.definition().clone();
    /// next.rules.reachable = true;
    /// let strict = Schema::try_from(next)?;
    /// assert!(strict.parse("map.graaf", "Map { a: Town }").is_err());
    /// map.parse("map.graaf", "Map { a: Town }")?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn definition(&self) -> &Definition {
        &self.definition
    }

    /// The graph name expected before the opening brace.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.definition.name
    }

    /// Read a graph and check every payload, endpoint pair and selected graph rule.
    /// The resulting graph borrows its IDs from the text and its kinds from this schema.
    ///
    /// ```
    /// use graaf_format::runtime::Schema;
    /// let schema = Schema::from_str_at("map.schema.graaf", r#"
    ///     Schema {
    ///         name: "Map"
    ///         City: Node("String")
    ///         City -edge("rail")-> City
    ///     }
    /// "#)?;
    /// let map = schema.parse("map.graaf", r#"Map {
    ///     a: City("Paris")
    ///     b: City("Amsterdam")
    ///     a -rail-> b
    /// }"#)?;
    /// assert_eq!(map.edges()[0].kind, "rail");
    /// # Ok::<(), graaf_format::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Return the document path, field path and byte range of the first error.
    pub fn parse<'s>(
        &'s self,
        path: impl AsRef<Path>,
        source: &'s str,
    ) -> Result<Graph<'s>, Error> {
        Graph::read::<false>(self, source)
            .map(|(graph, _)| graph)
            .map_err(|e| e.in_document(path.as_ref()))
    }

    /// Keep a byte range for each field in a checked document.
    ///
    /// ```
    /// # use graaf_format::runtime::Schema;
    /// let map = Schema::from_str_at("map.schema.graaf", r#"Schema { name: "Map" Town: Unit }"#)?;
    /// let text = "Map { north: Town }";
    /// let (graph, spans) = map.parse_with_spans("city.graaf", text)?;
    /// assert_eq!(&text[spans["nodes[0].id"].clone()], graph.nodes()[0].id);
    /// # Ok::<(), graaf_format::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Return the same diagnostic as [`Self::parse`] for an invalid document.
    pub fn parse_with_spans<'s>(
        &'s self,
        path: impl AsRef<Path>,
        source: &'s str,
    ) -> Result<(Graph<'s>, crate::SourceMap), Error> {
        Graph::read::<true>(self, source).map_err(|e| e.in_document(path.as_ref()))
    }

    /// Check a graph before formatting it. Comments are discarded.
    ///
    /// # Errors
    ///
    /// Return the same diagnostic as [`Self::parse`] for an invalid document.
    pub fn format(&self, path: impl AsRef<Path>, source: &str) -> Result<String, Error> {
        self.parse(path, source).map(|graph| graph.to_string())
    }

    /// Suggest compatible arrows or targets for an incomplete document.
    ///
    /// ```
    /// # use graaf_format::{runtime::Schema, Expected};
    /// let schema = Schema::from_str_at("schema.graaf", r#"
    ///     Schema { name: "Map" Town: Unit Town -edge("road")-> Town }
    /// "#)?;
    /// assert_eq!(schema.expected("Map { a: Town a -"), Some(Expected::EdgeKind(vec!["road"])));
    /// # Ok::<(), graaf_format::Error>(())
    /// ```
    #[must_use]
    pub fn expected<'s>(&'s self, prefix: &'s str) -> Option<Expected<'s>> {
        parser::expected_with(prefix, self)
    }

    pub(super) fn endpoints(&self, name: &str) -> &Endpoints {
        &self.arrows[name]
    }

    fn compile(graph: Checked<Definition>) -> Result<Self, Violation> {
        let definition = graph.into_inner();
        if !is_identifier(&definition.name) {
            return Err(Violation::at("name", "expected a graph identifier"));
        }
        let mut kinds = HashMap::with_capacity(definition.kinds.len());
        for (i, kind) in definition.kinds.iter().enumerate() {
            if !is_identifier(&kind.name)
                || !kind.name.starts_with(|c: char| c.is_ascii_uppercase())
            {
                return Err(Violation::at(
                    format!("kinds[{i}].name"),
                    "a node kind must start with an uppercase letter",
                ));
            }
            kinds.insert(kind.name.clone(), i);
        }
        let mut arrows = HashMap::new();
        for (i, relation) in definition.relations.iter().enumerate() {
            let name = relation.name();
            let label = || format!("relations[{i}].definition.edge");
            if !is_identifier(name) {
                return Err(Violation::at(label(), "expected an edge identifier"));
            }
            if relation.value.is_some() && !relation.fields.is_empty() {
                return Err(Violation::at(
                    format!("relations[{i}].fields"),
                    "an edge can have either a value or named fields",
                ));
            }
            let pairs = arrows.entry(name.to_owned()).or_insert_with(|| Endpoints {
                first: i,
                targets: HashMap::new(),
            });
            let first = &definition.relations[pairs.first];
            if first.value != relation.value || first.fields != relation.fields {
                return Err(
                    Violation::at(label(), format!("conflicting payloads for '{name}'"))
                        .with_conflict(format!("relations[{}].definition.edge", pairs.first)),
                );
            }
            let targets = pairs.targets.entry(relation.from.clone()).or_default();
            if let Some(previous) = targets.insert(relation.to.clone(), i) {
                return Err(Violation::at(
                    label(),
                    format!("duplicate declaration of '{name}' for these node kinds"),
                )
                .with_conflict(format!("relations[{previous}].definition.edge")));
            }
        }
        Ok(Self {
            definition,
            kinds,
            arrows,
        })
    }
}

impl TryFrom<Definition> for Schema {
    type Error = Violation;

    fn try_from(definition: Definition) -> Result<Self, Violation> {
        Self::compile(Checked::new(definition)?)
    }
}

impl fmt::Display for Schema {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&crate::to_string(&self.definition).map_err(|_| fmt::Error)?)
    }
}

impl Tag for Kind {
    fn name(&self) -> &str {
        &self.name
    }
    fn payload(&self) -> Payload {
        match self.definition {
            Shape::Unit => Payload::Unit,
            Shape::Node(_) => Payload::Newtype,
            Shape::Record(_) => Payload::Record,
        }
    }
}

impl Tag for Relation {
    fn name(&self) -> &str {
        let RelationKind::Edge(name) = &self.definition;
        name
    }

    fn payload(&self) -> Payload {
        if self.value.is_some() {
            Payload::Newtype
        } else if self.fields.is_empty() {
            Payload::Unit
        } else {
            Payload::Record
        }
    }
}

impl Vocabulary for Schema {
    type Kind = Kind;
    type Arrow = Relation;
    type Node<'s> = Node<'s>;
    type Edge<'s> = Edge<'s>;

    fn node_names<'s>(row: &Self::Node<'s>) -> (&'s str, &'s str) {
        (row.id, row.kind)
    }

    fn node<'s>(&'s self, row: de::Node<'s, Kind>) -> Result<Node<'s>, Error> {
        if let Some(fields) = row.metadata {
            reject_metadata(&fields)?;
        }
        let payload = row
            .payload
            .map_or(Ok(super::Payload::Unit), |value| row.kind.decode(value))
            .map_err(|e| e.under("kind"))?;
        Ok(Node {
            id: row.id,
            kind: row.kind.name(),
            payload,
        })
    }

    fn edge<'s>(&'s self, row: de::Edge<'s, Relation>) -> Result<Edge<'s>, Error> {
        if let Some(fields) = row.metadata {
            reject_metadata(&fields)?;
        }
        let relation = row.port.expect("the grammar requires a named edge");
        let payload = row
            .payload
            .map_or(Ok(super::Payload::Unit), |value| relation.decode(*value))
            .map_err(|e| e.under("relation"))?;
        Ok(Edge {
            from: row.from,
            to: row.to,
            kind: relation.name(),
            endpoints: self.endpoints(relation.name()),
            payload,
        })
    }

    fn layout(&self) -> &graaf_schema::Schema {
        &Records::SCHEMA
    }
    fn name(&self) -> &str {
        self.name()
    }
    fn kind(&self, name: &str) -> Option<&Kind> {
        Some(&self.definition.kinds[*self.kinds.get(name)?])
    }
    fn arrow(&self, name: &str) -> Option<&Relation> {
        Some(&self.definition.relations[self.arrows.get(name)?.first])
    }

    fn choices<'s>(&'s self, source: Option<&str>, expected: Expected<'s>) -> Expected<'s> {
        if !matches!(expected, Expected::EdgeKind(_)) {
            return Expected::EdgeKind(Vec::new());
        }
        Expected::EdgeKind(
            self.definition
                .relations
                .iter()
                .enumerate()
                .filter_map(|(i, r)| {
                    let pairs = self.endpoints(r.name());
                    (i == pairs.first && source.is_none_or(|k| pairs.targets.contains_key(k)))
                        .then_some(r.name())
                })
                .collect(),
        )
    }

    fn accepts(&self, arrow: &Relation, source: Option<&str>, target: &str) -> bool {
        self.endpoints(arrow.name()).accepts(source, target)
    }
}
