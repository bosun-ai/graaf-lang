use super::Error;
use graaf_schema::Segment;
use graaf_schema::Segment::Field;
use graaf_schema::{
    Declaration, GraphSchema, Kind, Payload, Requirements, SchemaInfo, is_identifier as identifier,
};
use serde::Serialize;
use serde_json::{Map, Value};
use std::fmt::Write;

type Object = Map<String, Value>;

/// Format typed data as a Graaf document.
///
/// Pass the value from `checked.graph()`. The formatter keeps declaration
/// order, chooses a consistent layout and may wrap a long paragraph. The output
/// contains no source comments. Use [`to_writer`] to write to a stream.
///
/// # Examples
///
/// This uses the `Map` type from [`from_str`](crate::from_str).
///
/// ```
/// # #[derive(graaf::GraphSchema, serde::Deserialize, serde::Serialize)]
/// # struct Map { #[graaf(nodes)] stops: Vec<Stop>, #[graaf(edges)] routes: Vec<Route> }
/// # #[derive(graaf::Node, serde::Deserialize, serde::Serialize)]
/// # struct Stop { #[graaf(id)] id: String, #[graaf(kind)] kind: Place }
/// # #[derive(graaf::NodeKind, serde::Deserialize, serde::Serialize)]
/// # enum Place { Park, Pier }
/// # #[derive(graaf::Edge, serde::Deserialize, serde::Serialize)]
/// # struct Route { #[graaf(from)] from: String, #[graaf(to)] to: String }
///
/// let map = graaf::from_str::<Map>("Map { lake: Park dock: Pier lake -> dock }")?;
/// let text = graaf::to_string(map.graph())?;
/// let reopened = graaf::from_str::<Map>(&text)?;
/// assert_eq!(reopened.outgoing(0).len(), 1);
/// # Ok::<(), graaf::Error>(())
/// ```
///
/// # Errors
///
/// Return an [`Error`] for a serialization failure, an invalid identifier
/// or a record that cannot be printed with this schema.
pub fn to_string<G: GraphSchema + Serialize>(graph: &G) -> Result<String, Error> {
    render(graph, |_| Ok(()))
}

/// Write UTF-8 Graaf directly to an output stream.
///
/// Use a buffered writer for files and flush it when you are done. The
/// writer visits the root separately for metadata, nodes and edges. A
/// custom serializer must select the same fields on each visit.
///
/// # Examples
///
/// ```
/// use graaf::{Checked, GraphSchema};
/// use serde::Serialize;
///
/// fn encode<G: GraphSchema + Serialize>(graph: &Checked<G>) -> Result<Vec<u8>, graaf::Error> {
///     let mut buffer = Vec::new();
///     graaf::to_writer(&mut buffer, graph.graph())?;
///     Ok(buffer)
/// }
/// ```
///
/// # Errors
///
/// Return the first output or serialization error with the field or row
/// path. The destination may already contain part of the document.
pub fn to_writer<G: GraphSchema + Serialize>(
    mut writer: impl std::io::Write,
    graph: &G,
) -> Result<(), Error> {
    render(graph, |chunk| {
        writer
            .write_all(chunk.as_bytes())
            .map_err(|e| Error::caused_by(0..0, e))?;
        chunk.clear();
        Ok(())
    })?;
    Ok(())
}

// The string path appends in place. A writer drains the same buffer after
// each complete row, retaining capacity for the next one.
fn render<G: GraphSchema + Serialize>(
    graph: &G,
    mut send: impl FnMut(&mut String) -> Result<(), Error>,
) -> Result<String, Error> {
    let schema = &G::SCHEMA;
    let mut root = crate::projection::metadata(graph)?;
    let entry = schema
        .entry
        .map(|key| take_id(&mut root, key).map(|id| (key, id)))
        .transpose()?;
    let mut text = format!("{} {{\n", schema.name);
    send(&mut text)?;
    let mut field = |name: &str, value: Value| {
        graph_field(&mut text, name, value, schema)
            .and_then(|()| send(&mut text))
            .map_err(|e| e.at(&Segment::path(&[Field(name)])))
    };
    for &name in schema.header {
        if let Some(value) = root.remove(name) {
            field(name, value)?;
        }
    }
    let footer: Vec<_> = schema
        .footer
        .iter()
        .filter_map(|&f| root.remove(f).map(|v| (f, v)))
        .collect();
    for (name, value) in sorted(root) {
        field(&name, value)?;
    }
    if let Some((key, id)) = entry {
        let _ = writeln!(text, "    entry: {id}");
        send(&mut text).map_err(|e| e.at(&Segment::path(&[Field(key)])))?;
    }
    crate::projection::each(graph, schema.nodes, graph.nodes().len(), |_, node| {
        write_node(&mut text, object(node)?, schema)?;
        send(&mut text)
    })?;
    let mut chain = Chain::default();
    let count = graph.edges().len();
    crate::projection::each(graph, schema.edges, count, |i, edge| {
        chain.append(&mut text, object(edge)?, schema)?;
        if i + 1 == count {
            text.push('\n');
        }
        send(&mut text)
    })?;
    for (i, (name, value)) in footer.into_iter().enumerate() {
        if i == 0 {
            text.push('\n');
        }
        graph_field(&mut text, name, value, schema)
            .and_then(|()| send(&mut text))
            .map_err(|e| e.at(&Segment::path(&[Field(name)])))?;
    }
    text.push_str("}\n");
    send(&mut text)?;
    Ok(text)
}

fn sorted(map: Object) -> Vec<(String, Value)> {
    let mut pairs: Vec<_> = map.into_iter().collect();
    pairs.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    pairs
}

fn graph_field(
    text: &mut String,
    field: &str,
    value: Value,
    schema: &SchemaInfo,
) -> Result<(), Error> {
    if !identifier(field) || (field == "entry" && schema.entry.is_some()) {
        return Err(Error::new(0..0, format!("invalid graph field '{field}'")));
    }
    let _ = write!(text, "    {field}");
    if let Some(fields) = schema.fields.resolve(field).map(|map| map.declaration)
        && value
            .as_object()
            .is_some_and(|group| group.values().all(|value| can_declare(value, fields)))
    {
        text.push_str(" {\n");
        for (name, value) in sorted(object(value)?) {
            let mut entry = object(value)?;
            text.push_str("        ");
            key(text, &name);
            let ty = take_id(&mut entry, fields.ty)?;
            let _ = write!(text, ": {ty}");
            let required = entry.remove(fields.required) == Some(Value::Bool(true));
            if let Some(default) = entry.remove(fields.default) {
                text.push_str(" = ");
                data(text, &default, 2);
            } else if !required {
                text.push('?');
            }
            if !entry.is_empty() {
                text.push_str(" with ");
                data(text, &Value::Object(entry), 2);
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
/// # Examples
///
/// ```
/// use graaf::{GraphSchema, Error};
/// use serde::Serialize;
///
/// fn first_node<G: GraphSchema>(graph: &G) -> Result<Option<String>, Error>
/// where
///     G::Node: Serialize,
/// {
///     graph.nodes().first().map(graaf_format::node_text::<G>).transpose()
/// }
/// ```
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
/// # Examples
///
/// ```
/// use graaf::{GraphSchema, Error};
/// use serde::Serialize;
///
/// fn edge_rows<G: GraphSchema>(graph: &G) -> Result<Vec<String>, Error>
/// where
///     G::Edge: Serialize,
/// {
///     graph.edges().iter().map(graaf_format::edge_text::<G>).collect()
/// }
/// ```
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
    Chain::default().append(&mut text, object(value)?, &G::SCHEMA)?;
    Ok(text.trim().to_owned())
}

/// Render a literal in the document's data grammar.
///
/// # Examples
///
/// ```
/// use graaf_format::data_text;
/// use serde_json::json;
///
/// assert_eq!(data_text(&json!("Park")), r#""Park""#);
/// assert_eq!(data_text(&json!(42)), "42");
/// ```
#[cfg(feature = "syntax")]
#[must_use]
pub fn data_text(value: &Value) -> String {
    let mut text = String::new();
    data(&mut text, value, 1);
    text
}

fn can_declare(value: &Value, fields: &Declaration) -> bool {
    value
        .get(fields.ty)
        .and_then(Value::as_str)
        .is_some_and(identifier)
        && value
            .get(fields.required)
            .and_then(Value::as_bool)
            .is_some_and(|required| !required || value.get(fields.default).is_none())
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

fn take_id(map: &mut Object, key: &str) -> Result<String, Error> {
    match map.remove(key) {
        Some(Value::String(id)) if identifier(&id) => Ok(id),
        _ => Err(
            Error::new(0..0, format!("expected an identifier in '{key}'"))
                .at(&Segment::path(&[Field(key)])),
        ),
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

pub(super) fn node_head(text: &mut String, id: &str, entry: bool, kind: &str) {
    let prefix = if id == "entry" && entry { "node " } else { "" };
    let _ = write!(text, "\n    {prefix}{id}: {kind}");
}

pub(super) fn payload(text: &mut String, value: &Value, record: bool) {
    text.push(if record { ' ' } else { '(' });
    data(text, value, 1);
    if !record {
        text.push(')');
    }
}

fn write_node(text: &mut String, mut node: Object, schema: &SchemaInfo) -> Result<(), Error> {
    let id = take_id(&mut node, schema.id)?;
    let (kind, value) = if let Some(key) = schema.action {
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
    node_head(text, &id, schema.entry.is_some(), kind.name);
    if let Some(map) = value.as_object() {
        record(
            text,
            ordered(map).iter().map(|(k, v)| (k.as_str(), *v)),
            kind.positional.map(|arg| arg.field),
        );
    } else if !kind.unit {
        payload(text, &value, false);
    }
    if let Some(key) = schema.requires
        && let Some(value) = node.remove(key)
        && !value.is_null()
    {
        let facts: Requirements = serde_json::from_value(value)
            .map_err(|e| Error::caused_by(0..0, e).at(&Segment::path(&[Field(key)])))?;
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

/// Only the last target and final line width survive across arrows.
#[derive(Default)]
pub(super) struct Chain<T = String> {
    previous: Option<T>,
    width: usize,
}

impl<T: AsRef<str>> Chain<T> {
    pub(super) fn start(&self, text: &mut String, from: &str) -> usize {
        let start = text.len();
        if self.previous.as_ref().map(AsRef::as_ref) != Some(from) || self.width > 90 {
            let _ = write!(text, "\n    {from}");
        }
        start
    }

    pub(super) fn finish(&mut self, text: &str, start: usize, to: T) {
        let added = &text[start..];
        self.width = added
            .rsplit_once('\n')
            .map_or(self.width + added.len(), |(_, line)| line.len());
        self.previous = Some(to);
    }
}

impl Chain {
    fn append(
        &mut self,
        text: &mut String,
        mut edge: Object,
        schema: &SchemaInfo,
    ) -> Result<(), Error> {
        let from = take_id(&mut edge, schema.from)?;
        let to = take_id(&mut edge, schema.to)?;
        let start = self.start(text, &from);
        write_arrow(text, &mut edge, schema)?;
        text.push_str(&to);
        if !edge.is_empty() {
            text.push(' ');
            data(text, &Value::Object(edge), 1);
        }
        self.finish(text, start, to);
        Ok(())
    }
}

fn write_arrow(text: &mut String, edge: &mut Object, schema: &SchemaInfo) -> Result<(), Error> {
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
            return Err(Error::new(0..0, "expected an edge kind").at(&Segment::path(&[Field(key)])));
        }
        // Untagged host conditions stay in the edge record.
        text.push_str(" -> ");
        return Ok(());
    };
    let value = edge.remove(key);
    let value = value.as_ref().and_then(|v| v.get(kind.field));
    named_arrow(text, kind.name, |text| {
        if let Some(value) = value {
            payload(text, value, kind.payload == Payload::Record);
        }
    });
    Ok(())
}

pub(super) fn named_arrow(text: &mut String, name: &str, write_payload: impl FnOnce(&mut String)) {
    let _ = write!(text, " -{name}");
    write_payload(text);
    text.push_str("-> ");
}

fn ordered(map: &Object) -> Vec<(&String, &Value)> {
    let mut pairs: Vec<_> = map.iter().collect();
    pairs.sort_unstable_by_key(|(name, _)| *name);
    pairs
}

pub(super) fn record<'a>(
    text: &mut String,
    entries: impl ExactSizeIterator<Item = (&'a str, &'a Value)> + Clone,
    positional: Option<&str>,
) {
    if let Some(key) = positional
        && let Some((_, value)) = entries.clone().find(|(k, _)| *k == key)
    {
        payload(text, value, false);
        if entries.len() == 1 {
            return;
        }
    }
    text.push(' ');
    fields(text, entries.filter(|(key, _)| Some(*key) != positional), 1);
}

fn fields<'a>(
    text: &mut String,
    entries: impl Iterator<Item = (&'a str, &'a Value)> + Clone,
    depth: usize,
) {
    let count = entries.clone().take(3).count();
    if count == 0 {
        text.push_str("{}");
        return;
    }
    let compact = count <= 2
        && entries.clone().all(|(_, v)| {
            !v.is_object()
                && !v.is_array()
                && v.as_str()
                    .is_none_or(|s| s.len() <= 40 && !s.contains('\n'))
        });
    let pad = if compact {
        String::new()
    } else {
        "    ".repeat(depth)
    };
    text.push('{');
    for (i, (field, v)) in entries.enumerate() {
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

fn data(text: &mut String, value: &Value, depth: usize) {
    match value {
        Value::String(s) if crate::block::write(text, s, depth) => {}
        Value::Object(map) => fields(
            text,
            ordered(map).iter().map(|(k, v)| (k.as_str(), *v)),
            depth,
        ),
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
