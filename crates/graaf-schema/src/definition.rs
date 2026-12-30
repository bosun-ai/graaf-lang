//! The schema language is itself a derived Graaf graph. Only this vocabulary
//! is fixed. Relations in this graph describe arrows in another document.
use super::scalar::Scalar;
use graaf_derive::{Edge, EdgeKind, GraphSchema, Node, NodeKind};
use serde::{Deserialize, Deserializer, Serialize, de};
use std::collections::BTreeMap;

/// The required fields of a record, ordered by name.
pub type RecordFields = BTreeMap<String, Scalar>;

/// A schema written as an ordinary Graaf graph of node kinds and relations.
///
/// Use the graph API to inspect it. Turn a definition into a checked
/// [`CompiledSchema`](crate::CompiledSchema) with `CompiledSchema::try_from(definition)` before
/// reading instances. That step also checks names and conflicting pairs.
///
/// ```
/// use graaf::{SchemaDefinition, Schema};
/// let text = r#"Schema { name: "Map" Town: Unit Town -edge("road")-> Town }"#;
/// let graph = graaf::from_str::<SchemaDefinition>(text)?;
/// assert_eq!(graph.outgoing(0).count(), 1);
/// let schema = Schema::try_from(graph.into_inner())?;
/// assert_eq!(schema.name(), "Map");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize, GraphSchema)]
#[cfg_attr(
    feature = "schemars",
    derive(schemars::JsonSchema),
    schemars(
        description = "Editable data describing node kinds, allowed connections and graph rules."
    )
)]
#[graaf(name = "Schema", header(name, rules))]
#[serde(deny_unknown_fields)]
pub struct SchemaDefinition {
    /// Graph name before the opening brace in an instance.
    pub name: String,
    /// Checks applied to each instance.
    #[serde(
        default,
        skip_serializing_if = "SchemaRules::empty",
        deserialize_with = "record"
    )]
    #[cfg_attr(feature = "schemars", schemars(with = "SchemaRules"))]
    pub rules: SchemaRules,
    /// Kinds in declaration order.
    #[graaf(nodes)]
    #[serde(deserialize_with = "records")]
    #[cfg_attr(feature = "schemars", schemars(with = "Vec<KindDefinition>"))]
    pub kinds: Vec<KindDefinition>,
    /// Allowed pairs in declaration order.
    #[graaf(edges)]
    #[serde(deserialize_with = "records")]
    #[cfg_attr(feature = "schemars", schemars(with = "Vec<RelationDefinition>"))]
    pub relations: Vec<RelationDefinition>,
}

impl SchemaDefinition {
    /// Read a definition with named fields from a Serde decoder.
    ///
    /// Use this when embedding an editable definition in another document.
    /// For a checked schema, deserialize [`CompiledSchema`](crate::CompiledSchema) directly.
    ///
    /// ```
    /// use graaf_schema::SchemaDefinition;
    /// use serde::Deserialize;
    ///
    /// #[derive(Deserialize)]
    /// struct Project {
    ///     #[serde(deserialize_with = "SchemaDefinition::from_record")]
    ///     schema: SchemaDefinition,
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Reject positional lists and malformed fields. Check references and
    /// constraints with [`CompiledSchema::try_from`](crate::CompiledSchema).
    pub fn from_record<'de, D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        record(decoder)
    }
}

// Serde structs normally also accept positional sequences. Keep the generated
// field decoder and require a map before handing it the first key.
fn record<'de, D: Deserializer<'de>, T: Deserialize<'de>>(decoder: D) -> Result<T, D::Error> {
    struct Named<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> de::Visitor<'de> for Named<T> {
        type Value = T;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a record with named fields")
        }

        fn visit_map<M: de::MapAccess<'de>>(self, map: M) -> Result<T, M::Error> {
            T::deserialize(de::value::MapAccessDeserializer::new(map))
        }
    }
    decoder.deserialize_map(Named(std::marker::PhantomData))
}

fn records<'de, D: Deserializer<'de>, T: Deserialize<'de>>(decoder: D) -> Result<Vec<T>, D::Error> {
    #[derive(Deserialize)]
    #[serde(transparent, bound(deserialize = "T: Deserialize<'de>"))]
    struct Row<T>(#[serde(deserialize_with = "record")] T);
    Ok(Vec::<Row<T>>::deserialize(decoder)?
        .into_iter()
        .map(|row| row.0)
        .collect())
}

/// Structural rules for graph instances. Each defaults to false.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize, Default)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct SchemaRules {
    /// Require an entry that reaches every node.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reachable: bool,
    /// Reject every directed cycle, including self-loops.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub acyclic: bool,
    /// Allow at most one edge per ordered pair of node IDs.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unique_edges: bool,
}

impl SchemaRules {
    fn empty(&self) -> bool {
        !(self.reachable || self.acyclic || self.unique_edges)
    }
}

impl From<&SchemaRules> for crate::Rules {
    fn from(value: &SchemaRules) -> Self {
        Self {
            reachable: value.reachable,
            acyclic: value.acyclic,
            unique_edges: value.unique_edges,
            ..Self::default()
        }
    }
}

/// A node in the type graph. Its name is the kind used in each instance.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize, Node)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct KindDefinition {
    /// Kind name, such as `Town`.
    #[graaf(id)]
    pub name: String,
    /// Data supplied after the kind name.
    #[graaf(kind)]
    pub definition: NodeShape,
    /// Name of the record field that can also be supplied in parentheses.
    /// The named spelling and the field's type stay the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub positional: Option<String>,
}

/// The data a node declaration must supply.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize, NodeKind)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub enum NodeShape {
    /// A bare kind, such as a leaf with no data.
    Unit,
    /// A single value in parentheses.
    Node(Scalar),
    /// A set of required, named fields in braces.
    Record(
        #[serde(deserialize_with = "unique_fields")]
        #[cfg_attr(feature = "schemars", schemars(with = "RecordFields"))]
        RecordFields,
    ),
}

/// One directed pair of allowed node kinds with an optional arrow payload.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize, Edge)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RelationDefinition {
    /// Source kind name.
    #[graaf(from)]
    pub from: String,
    /// Target kind name.
    #[graaf(to)]
    pub to: String,
    /// Name of the arrow in an instance.
    #[graaf(kind)]
    pub definition: RelationShape,
    /// Single value type, if the arrow takes a value in parentheses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Scalar>,
    /// Required fields for a record on the arrow. Leave empty for a bare or scalar arrow.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "unique_fields"
    )]
    #[cfg_attr(feature = "schemars", schemars(with = "RecordFields"))]
    pub fields: RecordFields,
}

/// The arrow that names a relationship in a project schema.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize, EdgeKind)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RelationShape {
    /// Allow a named structural edge between the two kinds.
    Edge(String),
}

// A regular Serde map silently overwrites earlier declarations in JSON.
// Reject the second occurrence just as the Graaf reader does.
fn unique_fields<'de, D: Deserializer<'de>>(decoder: D) -> Result<RecordFields, D::Error> {
    struct Unique;
    impl<'de> de::Visitor<'de> for Unique {
        type Value = RecordFields;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a record of field names and scalar types")
        }

        fn visit_map<M: de::MapAccess<'de>>(self, mut map: M) -> Result<RecordFields, M::Error> {
            let mut fields = RecordFields::new();
            while let Some(key) = map.next_key::<String>()? {
                if fields.contains_key(&key) {
                    return Err(de::Error::custom(format!("duplicate field `{key}`")));
                }
                fields.insert(key, map.next_value()?);
            }
            Ok(fields)
        }
    }
    decoder.deserialize_map(Unique)
}
