//! The file API pairs a checked vocabulary with the shared text reader.
use crate::{Error, Expected, GraphInstance, parser, reader};
use graaf_schema::{CompiledSchema, SchemaDefinition, Violation, Vocabulary};
use serde::{Deserialize, Serialize};
use std::{fmt, path::Path};

/// A checked schema that can read many documents without recompiling Rust.
///
/// Use [`Self::load`] for files and [`Self::from_str_at`] for editor buffers.
/// Serde also accepts the same graph as data. It checks every reference and
/// declaration before returning a schema.
#[derive(Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Schema(CompiledSchema);

// Packages exchange the editable definition. Use its identity and docs so
// a host describing both types gets one entry in the generated schema.
#[cfg(feature = "schemars")]
impl schemars::JsonSchema for Schema {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        SchemaDefinition::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        SchemaDefinition::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        SchemaDefinition::json_schema(generator)
    }
}

impl From<CompiledSchema> for Schema {
    fn from(schema: CompiledSchema) -> Self {
        Self(schema)
    }
}

impl TryFrom<SchemaDefinition> for Schema {
    type Error = Violation;
    fn try_from(definition: SchemaDefinition) -> Result<Self, Violation> {
        CompiledSchema::try_from(definition).map(Self)
    }
}

impl Schema {
    /// Read and check a UTF-8 schema file. Keep the result to parse more than one graph.
    ///
    /// ```no_run
    /// let schema = graaf_format::Schema::load("map.schema.graaf")?;
    /// assert_eq!(schema.name(), "Map");
    /// # Ok::<(), graaf_format::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Return the file path and the reason the file could not be read or checked.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        Self::from_str_at(path, &reader::read_source(path)?)
    }

    /// Check a `Schema { ... }` document held in memory. The path labels errors.
    ///
    /// # Errors
    ///
    /// Return the location of invalid syntax, references, names or conflicting declarations.
    pub fn from_str_at(path: impl AsRef<Path>, source: &str) -> Result<Self, Error> {
        let path = path.as_ref();
        reader::decode::<SchemaDefinition, _, false, false>(source, Self::try_from)
            .map(|(schema, _, _)| schema)
            .map_err(|error| error.in_document(path))
    }

    /// Compile a schema and locate its declarations in the same read.
    ///
    /// Use the returned map with this exact revision. Each range contains UTF-8 bytes.
    ///
    /// ```
    /// use graaf_format::Schema;
    /// let text = r#"Schema { name: "Library" Book: Record { pages: "u32" } }"#;
    /// let (schema, ranges) = Schema::from_str_with_spans("library.schema.graaf", text)?;
    /// assert_eq!(&text[ranges["kinds[0].definition.Record.pages"].clone()], r#""u32""#);
    /// schema.parse("books.graaf", "Library { first: Book { pages: 400 } }")?;
    /// # Ok::<(), graaf_format::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Return the same diagnostic as [`Self::from_str_at`] for an invalid schema.
    pub fn from_str_with_spans(
        path: impl AsRef<Path>,
        source: &str,
    ) -> Result<(Self, crate::SourceMap), Error> {
        reader::decode::<SchemaDefinition, _, true, false>(source, Self::try_from)
            .map(|(schema, fields, _)| (schema, fields))
            .map_err(|error| error.in_document(path.as_ref()))
    }

    /// Borrow the typed graph of declarations. To change it, clone the definition
    /// and check the new version with `Schema::try_from`.
    ///
    /// ```
    /// # use graaf_format::Schema;
    /// let map = Schema::from_str_at("map.schema.graaf", r#"Schema { name: "Map" Town: Unit }"#)?;
    /// let mut next = map.definition().clone();
    /// next.rules.reachable = true;
    /// let strict = Schema::try_from(next)?;
    /// assert!(strict.parse("map.graaf", "Map { a: Town }").is_err());
    /// map.parse("map.graaf", "Map { a: Town }")?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn definition(&self) -> &SchemaDefinition {
        self.0.definition()
    }

    /// The graph name expected before the opening brace.
    #[must_use]
    pub fn name(&self) -> &str {
        self.0.name()
    }

    /// Read a graph and check every payload, endpoint pair and selected graph rule.
    /// The resulting graph borrows its IDs from the text and its kinds from this schema.
    ///
    /// ```
    /// use graaf_format::Schema;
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
    ) -> Result<GraphInstance<'s>, Error> {
        GraphInstance::read::<false>(&self.0, source)
            .map(|(graph, _)| graph)
            .map_err(|e| e.in_document(path.as_ref()))
    }

    /// Keep a byte range for each field in a checked document.
    ///
    /// ```
    /// # use graaf_format::Schema;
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
    ) -> Result<(GraphInstance<'s>, crate::SourceMap), Error> {
        GraphInstance::read::<true>(&self.0, source).map_err(|e| e.in_document(path.as_ref()))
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
    /// # use graaf_format::{Expected, Schema};
    /// let schema = Schema::from_str_at("schema.graaf", r#"
    ///     Schema { name: "Map" Town: Unit Town -edge("road")-> Town }
    /// "#)?;
    /// assert_eq!(schema.expected("Map { a: Town a -"), Some(Expected::EdgeKind(vec!["road"])));
    /// # Ok::<(), graaf_format::Error>(())
    /// ```
    #[must_use]
    pub fn expected<'s>(&'s self, prefix: &'s str) -> Option<Expected<'s>> {
        parser::expected_with(prefix, &self.0)
    }

    /// List each allowed arrow name once, in declaration order. Use `None`
    /// for an endpoint whose kind you do not know yet.
    ///
    /// ```
    /// use graaf_format::Schema;
    /// let map = Schema::from_str_at("map.schema.graaf", r#"Schema {
    ///    name: "Map" Town: Unit Country: Unit Town -edge("in")-> Country
    /// }"#)?;
    /// assert_eq!(map.suggest_edges(Some("Town"), None).collect::<Vec<_>>(), ["in"]);
    /// # Ok::<(), graaf_format::Error>(())
    /// ```
    pub fn suggest_edges<'a>(
        &'a self,
        from: Option<&'a str>,
        to: Option<&'a str>,
    ) -> impl Iterator<Item = &'a str> {
        self.0.edge_names(from, to)
    }
}

impl fmt::Display for Schema {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&crate::to_string(self.definition()).map_err(|_| fmt::Error)?)
    }
}
