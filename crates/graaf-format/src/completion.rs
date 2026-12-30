//! Resolve one parser expectation. The editor owns replacement ranges and snippets.
use crate::{Expected, decode::Decode, expected, parser, print};
use graaf_schema::{
    CompiledSchema, EdgeRole, GraphSchema, NodeShape, Scalar, SchemaInfo, Vocabulary,
};
use serde::Serialize;
use serde_json::Value;

mod data;
use data::Step::{Item, Key};

/// What the suggested text means at this cursor.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum CompletionKind {
    /// A property on this record.
    Field,
    /// A literal, such as a boolean or a string from an enum.
    Value,
    /// A type name in a compact declaration.
    FieldType,
    /// The ID of a node already in the document.
    Node,
    /// A declared kind for a new node.
    NodeKind,
    /// A relationship, route or outcome.
    EdgeKind,
}

/// One suggestion for the word at the cursor. The host can filter partial words.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct Completion {
    /// Name to display without Graaf string delimiters.
    pub label: String,
    /// Text to insert, including quotes when needed. The editor supplies punctuation.
    pub insert_text: String,
    /// Role of the suggestion in this document.
    pub kind: CompletionKind,
    /// Type or title when available.
    pub detail: Option<String>,
    /// Field description from the host schema.
    pub documentation: Option<String>,
}

impl Completion {
    fn new(label: &str, kind: CompletionKind) -> Self {
        let mut insert_text = String::new();
        if kind == CompletionKind::Field {
            print::key(&mut insert_text, label);
        } else {
            insert_text.push_str(label);
        }
        Self {
            label: label.to_owned(),
            kind,
            insert_text,
            detail: None,
            documentation: None,
        }
    }

    fn boolean() -> Vec<Self> {
        names(["false", "true"], CompletionKind::Value)
    }
}

fn names<'a>(items: impl IntoIterator<Item = &'a str>, kind: CompletionKind) -> Vec<Completion> {
    items
        .into_iter()
        .map(|name| Completion::new(name, kind))
        .collect()
}

/// Suggest graph names, unused fields and literal values up to the cursor.
///
/// Generate the data schema once with `graaf_schemars::schema_for::<G>()` and
/// pass `schema.as_value()` on each keystroke. Use `&serde_json::Value::Null`
/// for graph names alone. Only local references are followed. Suggestions
/// are hints. Read a full graph to check it against the host type.
///
/// For a schema loaded from a file, use [`crate::Schema::complete`].
///
/// ```
/// use graaf::{SchemaDefinition, complete};
/// let prefix = "Schema { Town: ";
/// let items = complete::<SchemaDefinition>(prefix, &serde_json::Value::Null);
/// assert!(items.iter().any(|item| item.label == "Record"));
/// ```
#[must_use]
pub fn complete<G: GraphSchema>(prefix: &str, data: &Value) -> Vec<Completion> {
    resolve(Active::Host(&G::SCHEMA, data), expected::<G>(prefix))
}

pub(super) fn project(schema: &CompiledSchema, prefix: &str) -> Vec<Completion> {
    resolve(Active::File(schema), parser::expected_with(prefix, schema))
}

#[derive(Clone, Copy)]
enum Active<'a> {
    Host(&'a SchemaInfo, &'a Value),
    File(&'a CompiledSchema),
}

fn resolve(schema: Active<'_>, context: Option<Expected<'_>>) -> Vec<Completion> {
    use CompletionKind::{EdgeKind, Node, NodeKind};
    let Some(context) = context else {
        return Vec::new();
    };
    match context {
        Expected::Requirement(ids) | Expected::EdgeTarget(ids) => names(ids, Node),
        Expected::EdgeKind(kinds) | Expected::Outcomes(kinds) => names(kinds, EdgeKind),
        Expected::NodeKind { field } => match schema {
            Active::File(graph) => names(
                graph.definition().kinds.iter().map(|k| k.name.as_str()),
                NodeKind,
            ),
            Active::Host(graph, data) => {
                if let Some(values) = field.and_then(|key| data::root_values(data, key)) {
                    return values;
                }
                names(graph.kinds.iter().map(|k| k.name), NodeKind)
            }
        },
        Expected::Port | Expected::Outcome => {
            let Active::Host(graph, _) = schema else {
                return Vec::new();
            };
            let ports = graph.ports.iter().filter(|edge| match context {
                Expected::Port => edge.supports_dot(),
                _ => edge.role == EdgeRole::Outcome,
            });
            names(ports.map(|e| e.name), EdgeKind)
        }
        Expected::Key { path, excluded } => schema.fields(&path, Some(&excluded)),
        Expected::Value(path) => schema.fields(&path, None),
        Expected::FieldType(name) => match schema {
            Active::Host(graph, schema) => data::field_types(graph, schema, name),
            Active::File(_) => Vec::new(),
        },
    }
}

impl Active<'_> {
    fn fields(&self, path: &str, excluded: Option<&[String]>) -> Vec<Completion> {
        match self {
            Self::Host(graph, schema) => data::suggest(graph, schema, path, excluded),
            Self::File(schema) => project_fields(schema, path, excluded),
        }
    }
}

fn project_fields(
    schema: &CompiledSchema,
    path: &str,
    excluded: Option<&[String]>,
) -> Vec<Completion> {
    let layout = schema.layout();
    if path.is_empty() {
        return layout
            .entry
            .into_iter()
            .filter(|name| excluded.is_some_and(|keys| !keys.iter().any(|key| key == name)))
            .map(|name| Completion::new(name, CompletionKind::Field))
            .collect();
    }
    let parts = data::steps(path);
    let [Key(rows), Item, Key(tag), Key(name), tail @ ..] = &parts[..] else {
        return Vec::new();
    };
    let (scalar, fields) = if rows == layout.nodes && layout.action == Some(tag) {
        match schema.kind(name).map(|k| &k.definition) {
            Some(NodeShape::Node(ty)) => (Some(ty), None),
            Some(NodeShape::Record(fields)) => (None, Some(fields)),
            _ => return Vec::new(),
        }
    } else if rows == layout.edges && layout.port == Some(tag) {
        let Some(arrow) = schema.arrow(name) else {
            return Vec::new();
        };
        (arrow.value.as_ref(), Some(&arrow.fields))
    } else {
        return Vec::new();
    };
    if let Some(excluded) = excluded {
        return fields
            .into_iter()
            .flatten()
            .filter(|(name, _)| !excluded.contains(name))
            .map(|(name, ty)| Completion {
                detail: Some(ty.name().to_owned()),
                ..Completion::new(name, CompletionKind::Field)
            })
            .collect();
    }
    let ty = match tail {
        [] => scalar,
        [Key(key)] => fields.and_then(|map| map.get(key.as_ref())),
        _ => None,
    };
    match ty {
        Some(Scalar::Bool) => Completion::boolean(),
        _ => Vec::new(),
    }
}
