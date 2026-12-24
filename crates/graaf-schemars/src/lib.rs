//! Attach Graaf's topology contract to the JSON Schema of the underlying data.
use graaf_schema::GraphSchema;
use schemars::JsonSchema;

/// Return the data schema with the graph contract under `x-graaf`.
/// JSON Schema consumers that ignore extensions still see the original data shape.
///
/// # Panics
/// If a custom schema is not an object or cannot be represented as JSON.
#[must_use]
pub fn schema_for<G: GraphSchema + JsonSchema>() -> serde_json::Value {
    let mut schema = serde_json::json!(schemars::schema_for!(G));
    schema["x-graaf"] = serde_json::json!(G::SCHEMA);
    schema
}
