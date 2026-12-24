use super::Error;
use graaf_schema::{GraphSchema, Kind, Schema};
use serde::Serialize;
use serde_json::{Map, Value};
use std::fmt::Write;

type Object = Map<String, Value>;

/// Print a graph in declaration order. Consecutive plain transitions become chains.
///
/// # Errors
/// Returns an error when the Serde representation disagrees with the graph schema
/// or an identifier cannot be expressed in Graaf.
pub fn to_string<G: GraphSchema + Serialize>(graph: &G) -> Result<String, Error> {
    let schema = &G::SCHEMA;
    let raw = serde_json::to_value(graph).map_err(|e| Error::new(0..0, e.to_string()))?;
    let mut root = object(raw)?;
    let nodes = sequence(&mut root, schema.nodes)?;
    let edges = sequence(&mut root, schema.edges)?;
    let entry = schema
        .entry
        .map(|key| take_id(&mut root, key))
        .transpose()?;
    let mut text = format!("{} {{\n", schema.name);
    for (field, value) in ordered(&root) {
        if !identifier(field) || (field == "entry" && entry.is_some()) {
            return Err(Error::new(0..0, format!("invalid graph field '{field}'")));
        }
        let _ = write!(text, "    {field}: ");
        data(&mut text, value, 1);
        text.push('\n');
    }
    if let Some(id) = entry {
        let _ = writeln!(text, "    entry: {id}");
    }
    for node in nodes {
        write_node(&mut text, object(node)?, schema)?;
    }
    if !edges.is_empty() {
        text.push('\n');
        write_edges(&mut text, edges, schema)?;
        text.push('\n');
    }
    text.push_str("}\n");
    Ok(text)
}

fn object(value: Value) -> Result<Object, Error> {
    if let Value::Object(map) = value {
        return Ok(map);
    }
    Err(Error::new(0..0, "expected a record"))
}

fn sequence(map: &mut Object, key: &str) -> Result<Vec<Value>, Error> {
    match map.remove(key) {
        Some(Value::Array(values)) => Ok(values),
        None => Ok(Vec::new()),
        _ => Err(Error::new(0..0, format!("expected a list in '{key}'"))),
    }
}

fn identifier(value: &str) -> bool {
    value.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

fn take_id(map: &mut Object, key: &str) -> Result<String, Error> {
    match map.remove(key) {
        Some(Value::String(id)) if identifier(&id) => Ok(id),
        _ => Err(Error::new(
            0..0,
            format!("expected an identifier in '{key}'"),
        )),
    }
}

fn action(map: &mut Object, kinds: &'static [Kind]) -> Result<(&'static Kind, Value), Error> {
    let mut matches = kinds.iter().filter(|k| map.contains_key(k.field));
    let Some(kind) = matches.next() else {
        return Err(Error::new(0..0, "missing node kind"));
    };
    if matches.next().is_some() {
        return Err(Error::new(0..0, "more than one node kind"));
    }
    Ok((kind, map.remove(kind.field).unwrap_or_default()))
}

fn write_node(text: &mut String, mut node: Object, schema: &Schema) -> Result<(), Error> {
    let id = take_id(&mut node, schema.id)?;
    let (kind, payload) = if let Some(key) = schema.action {
        match node.remove(key) {
            Some(Value::String(tag)) => {
                let unit = schema
                    .kinds
                    .iter()
                    .find(|k| k.unit && k.field == tag)
                    .ok_or_else(|| Error::new(0..0, "unknown unit variant"))?;
                (unit, Value::Null)
            }
            Some(Value::Object(mut object)) if object.len() == 1 => {
                action(&mut object, schema.kinds)?
            }
            _ => return Err(Error::new(0..0, format!("expected a variant in '{key}'"))),
        }
    } else {
        action(&mut node, schema.kinds)?
    };
    let prefix = if id == "entry" && schema.entry.is_some() {
        "node "
    } else {
        ""
    };
    let _ = write!(text, "\n    {prefix}{id}: {}", kind.name);
    if payload.is_object() {
        text.push(' ');
        data(text, &payload, 1);
    } else if !kind.unit {
        text.push('(');
        data(text, &payload, 1);
        text.push(')');
    }
    if !node.is_empty() {
        text.push_str(" with ");
        data(text, &Value::Object(node), 1);
    }
    text.push('\n');
    Ok(())
}

fn write_edges(text: &mut String, edges: Vec<Value>, schema: &Schema) -> Result<(), Error> {
    let mut previous = None;
    for raw in edges {
        let mut edge = object(raw)?;
        let from = take_id(&mut edge, schema.from)?;
        let to = take_id(&mut edge, schema.to)?;
        let port = schema.port.and_then(|key| {
            let value = edge.get(key)?.as_str()?;
            let kind = schema.ports.iter().find(|k| k.field == value)?;
            edge.remove(key);
            Some(kind.name)
        });
        if previous.as_ref() != Some(&from) || port.is_some() || !edge.is_empty() {
            if !text.ends_with('\n') {
                text.push('\n');
            }
            let _ = write!(text, "    {from}");
            if let Some(port) = port {
                let _ = write!(text, ".{port}");
            }
        }
        let _ = write!(text, " -> {to}");
        previous = if edge.is_empty() {
            Some(to)
        } else {
            text.push(' ');
            data(text, &Value::Object(edge), 1);
            None
        };
    }
    Ok(())
}

fn ordered(map: &Object) -> Vec<(&String, &Value)> {
    let mut pairs: Vec<_> = map.iter().collect();
    pairs.sort_unstable_by_key(|(name, _)| *name);
    pairs
}

fn data(text: &mut String, value: &Value, depth: usize) {
    match value {
        Value::String(s) if s.contains('\n') && !s.contains("\"\"\"") && !s.contains('\r') => {
            let pad = "    ".repeat(depth + 1);
            text.push_str("\"\"\"\n");
            for line in s.split('\n') {
                if !line.is_empty() {
                    text.push_str(&pad);
                }
                text.push_str(line);
                text.push('\n');
            }
            text.push_str(&pad);
            text.push_str("\"\"\"");
        }
        Value::Object(map) if !map.is_empty() => {
            let compact = map.len() <= 2
                && map.values().all(|v| {
                    !v.is_object()
                        && !v.is_array()
                        && v.as_str()
                            .is_none_or(|s| s.len() <= 40 && !s.contains('\n'))
                });
            let pad = "    ".repeat(depth);
            text.push('{');
            for (i, (field, v)) in ordered(map).into_iter().enumerate() {
                if compact {
                    if i != 0 {
                        text.push(',');
                    }
                    text.push(' ');
                } else {
                    let _ = write!(text, "\n{pad}    ");
                }
                if identifier(field) {
                    text.push_str(field);
                } else {
                    let _ = write!(text, "{}", Value::String(field.clone()));
                }
                text.push_str(": ");
                data(text, v, depth + 1);
            }
            if compact {
                text.push(' ');
            } else {
                let _ = write!(text, "\n{pad}");
            }
            text.push('}');
        }
        Value::Array(values) => {
            text.push('[');
            for (i, element) in values.iter().enumerate() {
                if i > 0 {
                    text.push_str(", ");
                }
                data(text, element, depth + 1);
            }
            text.push(']');
        }
        _ => {
            let _ = write!(text, "{value}");
        }
    }
}
