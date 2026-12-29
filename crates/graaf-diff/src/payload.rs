use crate::{Change, Error, rename::Names};
use graaf_schema::{Edge, GraphSchema, Node};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

type Object = Map<String, Value>;

/// Serde owns field names, flattened enums, defaults and host metadata.
/// The checked schema owns references. No arbitrary string is an identity.
pub(crate) struct Payload {
    fields: Object,
    pub nodes: Vec<Value>,
    pub edges: Vec<Value>,
}

impl Payload {
    /// Serialize one revision, checking its graph references and mapping them to comparison keys.
    pub fn read<G: GraphSchema + Serialize>(
        side: &str,
        graph: &G,
        names: &Names<'_>,
    ) -> Result<Self, Error> {
        let schema = G::SCHEMA;
        let Value::Object(mut fields) =
            serde_path_to_error::serialize(graph, serde_json::value::Serializer)
                .map_err(|error| Error::encode(side, error))?
        else {
            return Err(Error::at(side, "expected graph fields"));
        };
        let mut nodes = collection(&mut fields, side, schema.nodes, graph.nodes().len())?;
        let mut edges = collection(&mut fields, side, schema.edges, graph.edges().len())?;
        if let (Some(key), Some(id)) = (schema.entry, graph.entry()) {
            reference(&mut fields, key, id, || format!("{side}.{key}"))?;
            fields.insert(key.into(), Value::from(names.resolve(id)));
        }
        for (i, (value, node)) in nodes.iter_mut().zip(graph.nodes()).enumerate() {
            let row = value.as_object_mut().ok_or_else(|| {
                Error::at(
                    format!("{side}.{}[{i}]", schema.nodes),
                    "expected node fields",
                )
            })?;
            reference(row, schema.id, node.id(), || {
                format!("{side}.{}[{i}].{}", schema.nodes, schema.id)
            })?;
            if let Some(key) = schema.requires {
                let facts = node.requirements();
                let mut refs = facts
                    .iter()
                    .map(|r| Value::String(format!("{}.{}", names.resolve(r.node()), r.port())));
                match facts.len() {
                    0 => {
                        row.remove(key);
                    }
                    1 => {
                        row.insert(key.into(), refs.next().unwrap());
                    }
                    _ => {
                        row.insert(key.into(), Value::Array(refs.collect()));
                    }
                }
            }
        }
        for (i, (value, edge)) in edges.iter_mut().zip(graph.edges()).enumerate() {
            let row = value.as_object_mut().ok_or_else(|| {
                Error::at(
                    format!("{side}.{}[{i}]", schema.edges),
                    "expected edge fields",
                )
            })?;
            for (key, id) in [
                (schema.from, edge.source_id()),
                (schema.to, edge.target_id()),
            ] {
                reference(row, key, id, || {
                    format!("{side}.{}[{i}].{key}", schema.edges)
                })?;
            }
            if let (Some(port), Some(variant)) = (schema.port, edge.variant())
                && variant.unit
                && Some(variant.name) == schema.default_port
            {
                row.insert(port.into(), Value::from(variant.field));
            }
        }
        Ok(Self {
            fields,
            nodes,
            edges,
        })
    }

    /// Consume graph fields on both sides and append differences in field name order.
    pub fn compare_fields(&mut self, next: &mut Self, changes: &mut Vec<Change>) {
        let fields: BTreeSet<_> = self
            .fields
            .keys()
            .chain(next.fields.keys())
            .cloned()
            .collect();
        for field in fields {
            let before = self.fields.remove(&field);
            let after = next.fields.remove(&field);
            if before != after {
                changes.push(Change::Field {
                    field,
                    before,
                    after,
                });
            }
        }
    }
}

fn reference(
    row: &mut Object,
    key: &str,
    id: &str,
    path: impl FnOnce() -> String,
) -> Result<(), Error> {
    if row.remove(key).as_ref().and_then(Value::as_str) != Some(id) {
        return Err(Error::at(
            path(),
            "serialized identifier differs from the checked graph",
        ));
    }
    Ok(())
}

fn collection(fields: &mut Object, side: &str, key: &str, len: usize) -> Result<Vec<Value>, Error> {
    match fields.remove(key) {
        Some(Value::Array(rows)) if rows.len() == len => Ok(rows),
        None if len == 0 => Ok(Vec::new()),
        _ => Err(Error::at(
            format!("{side}.{key}"),
            format!("expected {len} rows in declaration order"),
        )),
    }
}
