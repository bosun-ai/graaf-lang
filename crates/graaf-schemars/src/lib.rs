//! Attach Graaf's topology contract to the JSON Schema of the underlying data.
use graaf_schema::GraphSchema;
use schemars::{JsonSchema, Schema};

/// Return the data schema with the graph contract under `x-graaf`.
/// JSON Schema consumers that ignore extensions still see the original data shape.
#[must_use]
pub fn schema_for<G: GraphSchema + JsonSchema>() -> Schema {
    let mut schema = schemars::schema_for!(G);
    schema.insert("x-graaf".into(), serde_json::json!(G::SCHEMA));
    schema
}
