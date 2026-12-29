use graaf_schema::GraphSchema;
use schemars::{JsonSchema, Schema};
use serde_json::{Value, json};
use std::collections::HashSet;

/// Return the data schema with the graph contract under `x-graaf`.
/// Payload references point into the Serde schema, so field types, defaults,
/// descriptions and examples stay in one place. A custom schema that hides a
/// variant simply has no pointer to it.
///
/// # Examples
///
/// ```
/// use graaf::{Edge, GraphSchema, Node, NodeKind};
/// use schemars::JsonSchema;
///
/// #[derive(GraphSchema, JsonSchema)]
/// #[graaf(require(acyclic))]
/// struct Plan {
///     #[graaf(nodes)] steps: Vec<Step>,
///     #[graaf(edges)] links: Vec<Link>,
/// }
/// #[derive(Node, JsonSchema)]
/// struct Step {
///     #[graaf(id)] id: String,
///     #[graaf(kind)] kind: Action,
/// }
/// #[derive(NodeKind, JsonSchema)]
/// enum Action { Build, Test }
/// #[derive(Edge, JsonSchema)]
/// struct Link {
///     #[graaf(from)] from: String,
///     #[graaf(to)] to: String,
/// }
///
/// let schema = graaf_schemars::schema_for::<Plan>();
/// let graph = &schema.as_value()["x-graaf"];
/// assert_eq!(graph["nodes"], "steps");
/// assert_eq!(graph["rules"]["acyclic"], true);
/// ```
#[must_use]
pub fn schema_for<G: GraphSchema + JsonSchema>() -> Schema {
    let mut schema = schemars::schema_for!(G);
    let graph = G::SCHEMA;
    let mut extension = json!(graph);
    for (variants, collection, tag) in [
        ("kinds", graph.nodes, graph.action),
        ("ports", graph.edges, graph.port),
    ] {
        let root = schema.as_value();
        let Some(list) = property(root, "", collection) else {
            continue;
        };
        let Some(items) = child(root, &list, "items") else {
            continue;
        };
        let member = if let Some(name) = tag {
            let Some(tagged) = property(root, &items, name) else {
                continue;
            };
            tagged
        } else {
            items
        };
        if let Some(entries) = extension[variants].as_array_mut() {
            for entry in entries {
                if let Some(field) = entry["field"].as_str()
                    && let Some(path) = property(root, &member, field)
                {
                    entry["payload_schema"] = json!({"$ref": format!("#{path}")});
                }
            }
        }
    }
    schema.insert("x-graaf".into(), extension);
    schema
}

fn property(root: &Value, base: &str, key: &str) -> Option<String> {
    let key = key.replace('~', "~0").replace('/', "~1");
    child(root, base, &format!("properties/{key}"))
}

// Follow only schema composition and local references, never unrelated nested
// fields with the same spelling. A recursive host type may revisit a definition.
fn child(root: &Value, base: &str, suffix: &str) -> Option<String> {
    let mut paths = vec![base.to_owned()];
    let mut seen = HashSet::new();
    while let Some(path) = paths.pop() {
        let Some(value) = root.pointer(&path) else {
            continue;
        };
        if !seen.insert(path.clone()) {
            continue;
        }
        let candidate = format!("{path}/{suffix}");
        if root.pointer(&candidate).is_some() {
            return Some(candidate);
        }
        for key in ["oneOf", "anyOf", "allOf"] {
            if let Some(options) = value[key].as_array() {
                paths.extend(
                    (0..options.len())
                        .rev()
                        .map(|i| format!("{path}/{key}/{i}")),
                );
            }
        }
        if let Some(target) = value["$ref"].as_str().and_then(|r| r.strip_prefix('#')) {
            paths.push(target.to_owned());
        }
    }
    None
}
