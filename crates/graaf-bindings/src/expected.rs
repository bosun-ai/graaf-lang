use serde::Serialize;

/// What can follow a Graaf prefix at the cursor.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum Expected<'a> {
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
    /// Declared nodes compatible with the arrow at the cursor.
    EdgeTarget { nodes: Vec<&'a str> },
    /// A type name for a declaration.
    FieldType { field: &'a str },
    /// Keys already in the record should be excluded from suggestions.
    Key { path: String, excluded: Vec<String> },
    /// A value at a serialized field path.
    Value { path: String },
}

impl<'a> From<graaf::Expected<'a>> for Expected<'a> {
    fn from(hint: graaf::Expected<'a>) -> Self {
        match hint {
            graaf::Expected::NodeKind { field } => Self::NodeKind { field },
            graaf::Expected::Requirement(nodes) => Self::Requirement { nodes },
            graaf::Expected::Outcome => Self::Outcome { names: None },
            graaf::Expected::Outcomes(names) => Self::Outcome { names: Some(names) },
            graaf::Expected::Port => Self::Port,
            graaf::Expected::EdgeKind(names) => Self::EdgeKind { names },
            graaf::Expected::EdgeTarget(nodes) => Self::EdgeTarget { nodes },
            graaf::Expected::FieldType(field) => Self::FieldType { field },
            graaf::Expected::Key { path, excluded } => Self::Key { path, excluded },
            graaf::Expected::Value(path) => Self::Value { path },
        }
    }
}
