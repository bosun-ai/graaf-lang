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

macro_rules! methods {
    (|$file:ident| $(#[doc = $doc:literal] $method:ident($($key:ident: $arg:ty),*) -> $output:ty $run:block)*) => {
        pub(super) fn call(mut request: Request<'_>) -> Result<String, Diagnostic> {
            match request.op.as_str() {
                "schema_analysis" => {
                    let schema: Schema = request.argument("definition")?;
                    let source: String = request.argument("source")?;
                    request.op = request.argument("query")?;
                    let graph = schema.parse(request.document(), &source)
                        .map_err(|error| Diagnostic::syntax(request.document(), error))?;
                    request.query(graph.checked())
                }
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
                "rust": concat!("Schema::", stringify!($method)),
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
