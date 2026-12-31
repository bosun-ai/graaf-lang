//! Operations on schema files use a separate request name. A data schema is never installed in
//! the host registry. Its indexes are reconstructed by Rust on each request.
use crate::{diagnostic::Diagnostic, expected::Expected, request::Request};
use graaf::{GraphInstance, Schema};

/// A checked graph with outgoing links indexed by source position.
#[derive(serde::Serialize)]
#[cfg_attr(
    feature = "generate",
    derive(schemars::JsonSchema),
    schemars(rename = "GraphInstance")
)]
struct Snapshot<'s> {
    #[serde(flatten)]
    graph: GraphInstance<'s>,
    /// For each node position, the target and edge positions in document order.
    outgoing: Vec<Vec<crate::queries::IndexedLink>>,
}

impl<'s> From<GraphInstance<'s>> for Snapshot<'s> {
    fn from(graph: GraphInstance<'s>) -> Self {
        let outgoing = (0..graph.nodes().len())
            .map(|i| {
                graph
                    .outgoing(i)
                    .iter()
                    .map(|link| crate::queries::IndexedLink {
                        node: link.node.index(),
                        edge: link.edge.index(),
                    })
                    .collect()
            })
            .collect();
        Self { graph, outgoing }
    }
}

/// A checked project graph and the locations of its fields in the original text.
#[derive(serde::Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
struct GraphRead<'s> {
    graph: Snapshot<'s>,
    /// Half-open UTF-8 byte ranges by field path.
    locations: std::collections::HashMap<String, [usize; 2]>,
}

/// A checked schema and the UTF-8 byte ranges of its declarations.
#[derive(serde::Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
struct SchemaRead {
    definition: Schema,
    locations: std::collections::HashMap<String, [usize; 2]>,
}

/// One named Graaf document to check under both schemas.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
struct DocumentSource {
    document: String,
    source: String,
}

/// A missing diagnostic means the read succeeded under that schema.
#[derive(serde::Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
struct DocumentCheck {
    document: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    before: Option<Diagnostic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    after: Option<Diagnostic>,
}

impl From<graaf::diff::DocumentCheck> for DocumentCheck {
    fn from(result: graaf::diff::DocumentCheck) -> Self {
        let document = result.document.to_string_lossy().into_owned();
        let diagnostic = |error| Diagnostic::syntax(&document, error);
        Self {
            before: result.before.err().map(diagnostic),
            after: result.after.err().map(diagnostic),
            document,
        }
    }
}

/// Declaration changes and both reads of each supplied document.
#[derive(serde::Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
struct SchemaComparison {
    changes: Vec<graaf::diff::SchemaChange>,
    documents: Vec<DocumentCheck>,
}

macro_rules! methods {
    (@path $method:ident) => { concat!("Schema::", stringify!($method)) };
    (@path $method:ident as $owner:ident::$operation:ident) => { concat!(stringify!($owner), "::", stringify!($operation)) };
    (|$file:ident| $(#[doc = $doc:literal] $method:ident $(as $owner:ident::$operation:ident)? ($($key:ident: $arg:ty),*) -> $output:ty $run:block)*) => {
        pub(super) fn call(mut request: Request<'_>) -> Result<String, Diagnostic> {
            match request.op.as_str() {
                $(concat!("schema_", stringify!($method)) => {
                    $(let $key: $arg = request.argument(stringify!($key))?;)*
                    request.finish()?;
                    let $file = request.document();
                    let value: $output = $run;
                    Request::reply($file, &value)
                })*
                _ => Err(request.invalid("op", "unknown schema operation")),
            }
        }

        #[cfg(feature = "generate")]
        pub(super) fn describe(types: &mut schemars::SchemaGenerator) -> serde_json::Value {
            use serde_json::json;
            json!([$( {
                "name": concat!("schema_", stringify!($method)),
                "rust": methods!(@path $method $(as $owner::$operation)?),
                "doc": $doc.trim(),
                "args": [$([stringify!($key), types.subschema_for::<$arg>()]),*],
                "result": types.subschema_for::<$output>(),
            } ),*])
        }
    };
}

methods! {
    |file|
    /// Check a Schema document and keep the path on every error.
    from_str_at(source: String) -> Schema {
        Schema::from_str_at(file, &source).map_err(|e| Diagnostic::syntax(file, e))?
    }
    /// Check a schema and locate its declarations in the same read.
    from_str_with_spans(source: String) -> SchemaRead {
        let (definition, spans) = Schema::from_str_with_spans(file, &source).map_err(|e| Diagnostic::syntax(file, e))?;
        SchemaRead { definition, locations: crate::document::locations(spans) }
    }
    /// Compare declarations and check the supplied documents under both schemas.
    compare as diff::compare_schemas(before: Schema, after: Schema, documents: Vec<DocumentSource>) -> SchemaComparison {
        let files = documents.into_iter().map(|file| (file.document, file.source));
        let report = graaf::diff::compare_schemas(&before, &after, files)
            .map_err(|e| Diagnostic::comparison(file, e))?;
        SchemaComparison {
            changes: report.changes,
            documents: report.documents.into_iter().map(Into::into).collect(),
        }
    }
    /// Read the JSON representation of a Graaf schema, including its endpoint pairs.
    from_json_at(source: String) -> Schema {
        Schema::from_json_at(file, &source).map_err(|e| Diagnostic::syntax(file, e))?
    }
    /// Read a graph and check its payloads, endpoints and graph rules.
    parse(definition: Schema, source: String) -> Snapshot<'_> {
        definition.parse(file, &source).map_err(|e| Diagnostic::syntax(file, e))?.into()
    }
    /// Return the checked graph and UTF-8 byte ranges for its fields.
    parse_with_spans(definition: Schema, source: String) -> GraphRead<'_> {
        let (graph, spans) = definition.parse_with_spans(file, &source).map_err(|e| Diagnostic::syntax(file, e))?;
        GraphRead { graph: graph.into(), locations: crate::document::locations(spans) }
    }
    /// Suggest compatible arrows or target IDs at the cursor.
    expected(definition: Schema, source: String) -> Option<Expected<'_>> {
        definition.expected(&source).map(Into::into)
    }
    /// Check a graph before formatting it as Graaf text.
    format(definition: Schema, source: String) -> String {
        definition.format(file, &source).map_err(|e| Diagnostic::syntax(file, e))?
    }
    /// List compatible arrow names once, keeping the declared source and target pairs together.
    suggest_edges(definition: Schema, source_kind: Option<String>, target_kind: Option<String>) -> Vec<&str> {
        definition.suggest_edges(source_kind.as_deref(), target_kind.as_deref()).collect()
    }
    /// Write the schema itself as a Graaf document.
    to_string(definition: Schema) -> String { definition.to_string() }
}
