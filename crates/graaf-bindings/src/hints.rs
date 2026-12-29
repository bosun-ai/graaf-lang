use graaf::Expected;
use serde::Serialize;

/// What can follow a Graaf prefix at the cursor.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum Hint<'a> {
    /// A node variant, or the value of an ordinary root field.
    NodeKind {
        #[serde(skip_serializing_if = "Option::is_none")]
        field: Option<&'a str>,
    },
    /// A producer already declared in the document.
    Requirement { nodes: Vec<&'a str> },
    /// A result the producer can supply.
    Outcome {
        #[serde(skip_serializing_if = "Option::is_none")]
        names: Option<Vec<&'static str>>,
    },
    /// A route after a dot.
    Port,
    /// An arrow compatible with the source kind.
    EdgeKind { names: Vec<&'static str> },
    /// A type name for a declaration.
    FieldType { field: &'a str },
    /// Keys already in the record should be excluded from suggestions.
    Key { path: String, excluded: Vec<String> },
    /// A value at a serialized field path.
    Value { path: String },
}

impl<'a> From<Expected<'a>> for Hint<'a> {
    fn from(hint: Expected<'a>) -> Self {
        match hint {
            Expected::NodeKind { field } => Self::NodeKind { field },
            Expected::Requirement(nodes) => Self::Requirement { nodes },
            Expected::Outcome => Self::Outcome { names: None },
            Expected::Outcomes(names) => Self::Outcome { names: Some(names) },
            Expected::Port => Self::Port,
            Expected::EdgeKind(names) => Self::EdgeKind { names },
            Expected::FieldType(field) => Self::FieldType { field },
            Expected::Key { path, excluded } => Self::Key { path, excluded },
            Expected::Value(path) => Self::Value { path },
        }
    }
}
