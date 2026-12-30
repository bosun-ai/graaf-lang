//! Follow the serialized path that the parser already worked out. Only walk
//! schema composition and local references at the current path component.
use super::{Completion, CompletionKind};
use graaf_schema::SchemaInfo;
use serde_json::Value;
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashSet},
};

pub(super) enum Step<'a> {
    Key(Cow<'a, str>),
    Item,
    MapValue,
}

// Paths come from Segment::push. All list positions share an item schema.
pub(super) fn steps(mut path: &str) -> Vec<Step<'_>> {
    let mut result = Vec::new();
    while !path.is_empty() {
        path = path.strip_prefix('.').unwrap_or(path);
        if let Some(tail) = path.strip_prefix('[') {
            if tail.starts_with('"') {
                let mut stream = serde_json::Deserializer::from_str(tail).into_iter::<String>();
                let Some(Ok(key)) = stream.next() else {
                    return Vec::new();
                };
                result.push(Step::Key(Cow::Owned(key)));
                path = &tail[stream.byte_offset()..];
            } else {
                result.push(Step::Item);
                path = tail;
            }
            let Some((_, rest)) = path.split_once(']') else {
                return Vec::new();
            };
            path = rest;
        } else {
            let (field, rest) = path.split_at(path.find(['.', '[']).unwrap_or(path.len()));
            result.push(Step::Key(Cow::Borrowed(field)));
            path = rest;
        }
    }
    result
}

fn shapes<'a>(root: &'a Value, mut stack: Vec<&'a Value>) -> Vec<&'a Value> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    while let Some(node) = stack.pop() {
        if !seen.insert(std::ptr::from_ref(node)) {
            continue;
        }
        result.push(node);
        for key in ["oneOf", "anyOf", "allOf"] {
            if let Some(list) = node[key].as_array() {
                stack.extend(list.iter().rev());
            }
        }
        if let Some(reference) = node["$ref"].as_str().and_then(|r| r.strip_prefix('#'))
            && let Some(target) = root.pointer(reference)
        {
            stack.push(target);
        }
    }
    result
}

pub(super) fn root_values(root: &Value, key: &str) -> Option<Vec<Completion>> {
    let field = shapes(root, vec![root])
        .into_iter()
        .find_map(|s| s["properties"].get(key))?;
    Some(values(&shapes(root, vec![field])))
}

pub(super) fn field_types(graph: &SchemaInfo, schema: &Value, name: &str) -> Vec<Completion> {
    let Some(map) = graph.fields.resolve(name) else {
        return Vec::new();
    };
    let path = [
        Step::Key(map.output.into()),
        Step::MapValue,
        Step::Key(map.declaration.ty.into()),
    ];
    values(&at(schema, path))
        .into_iter()
        .filter(|value| {
            value.insert_text.starts_with('"') && graaf_schema::is_identifier(&value.label)
        })
        .map(|value| Completion::new(&value.label, CompletionKind::FieldType))
        .collect()
}

fn at<'s, 'a>(root: &'a Value, path: impl IntoIterator<Item = Step<'s>>) -> Vec<&'a Value> {
    let mut nodes = shapes(root, vec![root]);
    for step in path {
        let next = nodes
            .iter()
            .rev()
            .filter_map(|s| match &step {
                Step::Key(key) => s["properties"]
                    .get(key.as_ref())
                    .or_else(|| s.get("additionalProperties")),
                Step::Item => s.get("items"),
                Step::MapValue => s.get("additionalProperties"),
            })
            .collect();
        nodes = shapes(root, next);
        if nodes.is_empty() {
            break;
        }
    }
    nodes
}

pub(super) fn suggest(
    graph: &SchemaInfo,
    schema: &Value,
    path: &str,
    excluded: Option<&[String]>,
) -> Vec<Completion> {
    let nodes = at(schema, steps(path));
    let Some(excluded) = excluded else {
        return values(&nodes);
    };
    let mut fields = BTreeMap::new();
    for field in nodes {
        let Some(properties) = field["properties"].as_object() else {
            continue;
        };
        for (name, value) in properties {
            let key = if path.is_empty() && graph.entry == Some(name) {
                "entry"
            } else {
                name
            };
            if !excluded.iter().any(|k| k == key) {
                fields.entry(key).or_insert(value);
            }
        }
    }
    fields
        .into_iter()
        .map(|(name, value)| {
            let field = shapes(schema, vec![value]);
            let text = |key: &str| field.iter().find_map(|f| f[key].as_str());
            let detail = text("title")
                .map(str::to_owned)
                .or_else(|| text("format").map(format_name))
                .or_else(|| {
                    field
                        .iter()
                        .find_map(|part| type_name(&part["type"]))
                        .map(str::to_owned)
                });
            Completion {
                detail,
                documentation: text("description").map(str::to_owned),
                ..Completion::new(name, CompletionKind::Field)
            }
        })
        .collect()
}

fn values(nodes: &[&Value]) -> Vec<Completion> {
    let mut result = Vec::new();
    for node in nodes {
        if let Some(choices) = node["enum"].as_array() {
            result.extend(choices.iter().filter_map(literal));
        } else if let Some(value) = node.get("const") {
            result.extend(literal(value));
        } else if node["type"] == "boolean"
            || node["type"]
                .as_array()
                .is_some_and(|types| types.iter().any(|ty| ty == "boolean"))
        {
            result.extend(Completion::boolean());
        }
    }
    let mut seen = HashSet::new();
    result.retain(|candidate| seen.insert(candidate.insert_text.clone()));
    result
}

fn literal(value: &Value) -> Option<Completion> {
    if value.is_array() || value.is_object() || value.is_null() {
        return None;
    }
    let insert_text = value.to_string();
    Some(Completion {
        label: value.as_str().unwrap_or(&insert_text).to_owned(),
        insert_text,
        kind: CompletionKind::Value,
        detail: None,
        documentation: None,
    })
}

fn type_name(ty: &Value) -> Option<&str> {
    let name = ty.as_str().or_else(|| {
        ty.as_array()?
            .iter()
            .filter_map(Value::as_str)
            .find(|s| *s != "null")
    })?;
    match name {
        "string" => Some("String"),
        "boolean" => Some("bool"),
        "null" => None,
        name => Some(name),
    }
}

// Use the same names that appear in a Graaf schema. Preserve custom formats.
fn format_name(format: &str) -> String {
    let (kind, width) = format.split_at(
        format
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(format.len()),
    );
    match (kind, width) {
        ("double", "") => "f64".to_owned(),
        ("float", "") => "f32".to_owned(),
        ("uint", "8" | "16" | "32" | "64" | "128") => format!("u{width}"),
        ("int", "8" | "16" | "32" | "64" | "128") => format!("i{width}"),
        _ => format.to_owned(),
    }
}
