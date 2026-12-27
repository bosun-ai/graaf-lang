use super::Error;
use graaf_schema::{GraphSchema, Kind, Payload, Requirements, Schema, is_identifier as identifier};
use serde::Serialize;
use serde_json::{Map, Value};
use std::fmt::Write;

type Object = Map<String, Value>;

/// Print a graph in declaration order. Consecutive connections can share a chain.
///
/// # Errors
/// Returns an error when the Serde representation disagrees with the graph schema
/// or an identifier cannot be expressed in Graaf.
pub fn to_string<G: GraphSchema + Serialize>(graph: &G) -> Result<String, Error> {
    let schema = &G::SCHEMA;
    let raw =
        serde_path_to_error::serialize(graph, serde_json::value::Serializer).map_err(|e| {
            let path = crate::field::path_for(e.path());
            Error::caused_by(0..0, e.into_inner()).at(&path)
        })?;
    let mut root = object(raw)?;
    let nodes = sequence(&mut root, schema.nodes)?;
    let edges = sequence(&mut root, schema.edges)?;
    let entry = schema
        .entry
        .map(|key| take_id(&mut root, key))
        .transpose()?;
    let mut text = format!("{} {{\n", schema.name);
    for &field in schema.header {
        if let Some(value) = root.remove(field) {
            graph_field(&mut text, field, value, schema).map_err(|e| e.at(field))?;
        }
    }
    let footer: Vec<_> = schema
        .footer
        .iter()
        .filter_map(|&f| root.remove(f).map(|v| (f, v)))
        .collect();
    for (field, value) in sorted(root) {
        graph_field(&mut text, &field, value, schema).map_err(|e| e.at(&field))?;
    }
    if let Some(id) = entry {
        let _ = writeln!(text, "    entry: {id}");
    }
    for (i, node) in nodes.into_iter().enumerate() {
        object(node)
            .and_then(|row| write_node(&mut text, row, schema))
            .map_err(|e| e.under(&format!("{}[{i}]", schema.nodes)))?;
    }
    if !edges.is_empty() {
        text.push('\n');
        write_edges(&mut text, edges, schema)?;
        text.push('\n');
    }
    if !footer.is_empty() {
        text.push('\n');
        for (field, value) in footer {
            graph_field(&mut text, field, value, schema).map_err(|e| e.at(field))?;
        }
    }
    text.push_str("}\n");
    Ok(text)
}

fn sorted(map: Object) -> Vec<(String, Value)> {
    let mut pairs: Vec<_> = map.into_iter().collect();
    pairs.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    pairs
}

fn graph_field(text: &mut String, field: &str, value: Value, schema: &Schema) -> Result<(), Error> {
    if !identifier(field) || (field == "entry" && schema.entry.is_some()) {
        return Err(Error::new(0..0, format!("invalid graph field '{field}'")));
    }
    let _ = write!(text, "    {field}");
    if schema.parameters.contains(&field)
        && value
            .as_object()
            .is_some_and(|group| group.values().all(is_parameter))
    {
        text.push_str(" {\n");
        for (name, value) in sorted(object(value)?) {
            let mut parameter = object(value)?;
            text.push_str("        ");
            key(text, &name);
            let ty = take_id(&mut parameter, "type")?;
            let _ = write!(text, ": {ty}");
            let required = parameter.remove("required") == Some(Value::Bool(true));
            if let Some(default) = parameter.remove("default") {
                text.push_str(" = ");
                data(text, &default, 2);
            } else if !required {
                text.push('?');
            }
            if !parameter.is_empty() {
                text.push_str(" with ");
                data(text, &Value::Object(parameter), 2);
            }
            text.push('\n');
        }
        text.push_str("    }");
    } else {
        text.push_str(": ");
        data(text, &value, 1);
    }
    text.push('\n');
    Ok(())
}

/// Render a single node declaration without surrounding indentation.
///
/// # Errors
/// The row must follow its graph's schema.
#[cfg(feature = "syntax")]
pub fn node_text<G: GraphSchema>(node: &G::Node) -> Result<String, Error>
where
    G::Node: Serialize,
{
    let mut text = String::new();
    let value = serde_json::to_value(node).map_err(|e| Error::caused_by(0..0, e))?;
    write_node(&mut text, object(value)?, &G::SCHEMA)?;
    Ok(text.trim().to_owned())
}

/// Render a single connection, including its endpoints and metadata.
///
/// # Errors
/// The row must follow its graph's schema.
#[cfg(feature = "syntax")]
pub fn edge_text<G: GraphSchema>(edge: &G::Edge) -> Result<String, Error>
where
    G::Edge: Serialize,
{
    let mut text = String::new();
    let value = serde_json::to_value(edge).map_err(|e| Error::caused_by(0..0, e))?;
    write_edges(&mut text, vec![value], &G::SCHEMA)?;
    Ok(text.trim().to_owned())
}

/// Render a literal in the document's data grammar.
#[cfg(feature = "syntax")]
#[must_use]
pub fn data_text(value: &Value) -> String {
    let mut text = String::new();
    data(&mut text, value, 1);
    text
}

fn is_parameter(value: &Value) -> bool {
    value
        .get("type")
        .and_then(Value::as_str)
        .is_some_and(identifier)
        && value
            .get("required")
            .and_then(Value::as_bool)
            .is_some_and(|required| !required || value.get("default").is_none())
}

fn key(text: &mut String, field: &str) {
    if identifier(field) {
        text.push_str(field);
    } else {
        let _ = write!(text, "{}", Value::String(field.to_owned()));
    }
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
        _ => Err(Error::new(0..0, format!("expected a list in '{key}'")).at(key)),
    }
}

fn take_id(map: &mut Object, key: &str) -> Result<String, Error> {
    match map.remove(key) {
        Some(Value::String(id)) if identifier(&id) => Ok(id),
        _ => Err(Error::new(0..0, format!("expected an identifier in '{key}'")).at(key)),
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
    if let Some(key) = schema.requires
        && let Some(value) = node.remove(key)
        && !value.is_null()
    {
        let facts: Requirements =
            serde_json::from_value(value).map_err(|e| Error::caused_by(0..0, e).at(key))?;
        match facts.as_ref() {
            [one] => {
                let _ = write!(text, " requires {one}");
            }
            many => {
                text.push_str(" requires [");
                for (i, fact) in many.iter().enumerate() {
                    if i != 0 {
                        text.push_str(", ");
                    }
                    let _ = write!(text, "{fact}");
                }
                text.push(']');
            }
        }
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
    for (i, raw) in edges.into_iter().enumerate() {
        let context = |e: Error| e.under(&format!("{}[{i}]", schema.edges));
        let mut edge = object(raw).map_err(context)?;
        let from = take_id(&mut edge, schema.from).map_err(context)?;
        let to = take_id(&mut edge, schema.to).map_err(context)?;
        if previous.as_ref() != Some(&from)
            || text
                .rsplit_once('\n')
                .is_some_and(|(_, line)| line.len() > 90)
        {
            if !text.ends_with('\n') {
                text.push('\n');
            }
            let _ = write!(text, "    {from}");
        }
        write_arrow(text, &mut edge, schema).map_err(context)?;
        text.push_str(&to);
        if !edge.is_empty() {
            text.push(' ');
            data(text, &Value::Object(edge), 1);
        }
        previous = Some(to);
    }
    Ok(())
}

fn write_arrow(text: &mut String, edge: &mut Object, schema: &Schema) -> Result<(), Error> {
    let Some(key) = schema.port else {
        text.push_str(" -> ");
        return Ok(());
    };
    let named = match edge.get(key) {
        Some(Value::String(tag)) => schema
            .ports
            .iter()
            .find(|kind| kind.unit && kind.field == tag),
        Some(Value::Object(object)) if object.len() == 1 => schema
            .ports
            .iter()
            .find(|kind| !kind.unit && object.contains_key(kind.field)),
        _ => None,
    };
    let Some(kind) = named else {
        if schema.kind_required && edge.get(key).is_none_or(Value::is_null) {
            return Err(Error::new(0..0, "expected an edge kind").at(key));
        }
        // Untagged host conditions stay in the edge record.
        text.push_str(" -> ");
        return Ok(());
    };
    let _ = write!(text, " -{}", kind.name);
    if let Some(Value::Object(mut object)) = edge.remove(key) {
        let payload = object.remove(kind.field).expect("matched edge variant");
        if kind.payload == Payload::Record {
            text.push(' ');
            data(text, &payload, 1);
        } else {
            text.push('(');
            data(text, &payload, 1);
            text.push(')');
        }
    }
    text.push_str("-> ");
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
                key(text, field);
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
            let wrap = values.len() > 5
                || values.iter().any(|v| {
                    v.is_array()
                        || v.is_object()
                        || v.as_str().is_some_and(|s| s.contains('\n') || s.len() > 40)
                })
                || values
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::len)
                    .sum::<usize>()
                    > 60;
            text.push('[');
            for (i, element) in values.iter().enumerate() {
                if i > 0 {
                    text.push(',');
                }
                if wrap {
                    text.push('\n');
                    text.push_str(&"    ".repeat(depth + 1));
                } else if i > 0 {
                    text.push(' ');
                }
                data(text, element, depth + 1);
            }
            if wrap {
                text.push('\n');
                text.push_str(&"    ".repeat(depth));
            }
            text.push(']');
        }
        _ => {
            let _ = write!(text, "{value}");
        }
    }
}
