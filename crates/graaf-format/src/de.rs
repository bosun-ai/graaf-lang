//! Keep graph names in the input and feed records to Serde on demand.
//! Ordinary data keeps the JSON-compatible Serde representation.
use crate::{Error, decode::Decode};
use graaf_schema::{EdgeVariant, Kind, SchemaInfo};
use serde::de::{
    DeserializeSeed, Deserializer, IntoDeserializer, MapAccess, Visitor,
    value::{BorrowedStrDeserializer, MapAccessDeserializer, MapDeserializer, SeqDeserializer},
};
use serde_json::{Map, Value};
use std::borrow::Cow;

pub(super) type Object = Map<String, Value>;

pub(super) struct Document<'s, V: Decode + 's = SchemaInfo> {
    pub fields: Object,
    pub entry: Option<&'s str>,
    pub nodes: Vec<V::Node<'s>>,
    pub edges: Vec<V::Edge<'s>>,
}

impl<V: Decode> Default for Document<'_, V> {
    fn default() -> Self {
        Self {
            fields: Object::new(),
            entry: None,
            nodes: Vec::new(),
            edges: Vec::new(),
        }
    }
}

pub(super) struct Node<'s, K = Kind> {
    pub id: &'s str,
    pub kind: &'s K,
    pub payload: Option<Value>,
    // Scalars and lists share one optional pointer, independent of metadata.
    pub requirement: Option<Box<Value>>,
    pub metadata: Option<Box<Object>>,
}

pub(super) struct Edge<'s, A = EdgeVariant> {
    pub from: &'s str,
    pub to: &'s str,
    pub port: Option<&'s A>,
    // Plain arrows pay for one pointer instead of an inline JSON value.
    pub payload: Option<Box<Value>>,
    pub metadata: Option<Box<Object>>,
}

enum Field<'s> {
    Text(&'s str),
    Data(Value),
    Tagged(Tagged),
    Nodes(&'static SchemaInfo, Vec<Node<'s>>),
    Edges(&'static SchemaInfo, Vec<Edge<'s>>),
}

type Entry<'s> = (Cow<'static, str>, Field<'s>);

fn data<'s>(map: Object) -> impl Iterator<Item = Entry<'s>> {
    map.into_iter()
        .map(|(key, value)| (Cow::Owned(key), Field::Data(value)))
}

impl<'s> Document<'s> {
    /// Expose the parsed records to Serde under the names supplied by the graph schema.
    pub fn deserializer(self, schema: &'static SchemaInfo) -> impl Deserializer<'s, Error = Error> {
        let start = schema
            .entry
            .zip(self.entry)
            .map(|(key, id)| (key.into(), Field::Text(id)));
        let lists = [
            (schema.nodes.into(), Field::Nodes(schema, self.nodes)),
            (schema.edges.into(), Field::Edges(schema, self.edges)),
        ];
        record(data(self.fields).chain(start).chain(lists))
    }
}

impl<'s> Node<'s> {
    fn fields(self, schema: &'static SchemaInfo) -> impl Iterator<Item = Entry<'s>> {
        let tag = self.kind.field;
        let action = match (schema.action, self.payload) {
            (Some(_), Some(value)) => Field::Tagged(Tagged(tag, value)),
            (None, Some(value)) => Field::Data(value),
            (_, None) => Field::Text(tag),
        };
        let keys = [
            (schema.id.into(), Field::Text(self.id)),
            (schema.action.unwrap_or(tag).into(), action),
        ];
        let requirement = schema
            .requires
            .zip(self.requirement)
            .map(|(key, value)| (key.into(), Field::Data(*value)));
        let metadata = self.metadata.map_or_else(Object::new, |fields| *fields);
        keys.into_iter().chain(requirement).chain(data(metadata))
    }
}

impl<'s> Edge<'s> {
    fn fields(self, schema: &'static SchemaInfo) -> impl Iterator<Item = Entry<'s>> {
        let keys = [
            (schema.from.into(), Field::Text(self.from)),
            (schema.to.into(), Field::Text(self.to)),
        ];
        let port = schema.port.and_then(|key| {
            // Fill a required default only when neither the arrow nor the host
            // record supplied a condition. Optional fields retain their absence.
            let kind = self.port.or_else(|| {
                schema.implicit.filter(|_| {
                    self.metadata
                        .as_ref()
                        .is_none_or(|fields| !fields.contains_key(key))
                })
            })?;
            let field = match self.payload {
                None => Field::Text(kind.field),
                Some(value) => Field::Tagged(Tagged(kind.field, *value)),
            };
            Some((key.into(), field))
        });
        keys.into_iter()
            .chain(port)
            .chain(self.metadata.into_iter().flat_map(|map| data(*map)))
    }
}

struct Fields<'s, I> {
    entries: I,
    pending: Option<Field<'s>>,
}

fn record<'s, I: Iterator<Item = Entry<'s>>>(entries: I) -> MapAccessDeserializer<Fields<'s, I>> {
    MapAccessDeserializer::new(Fields {
        entries,
        pending: None,
    })
}

impl<'s, I: Iterator<Item = Entry<'s>>> MapAccess<'s> for Fields<'s, I> {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'s>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Error> {
        let Some((key, value)) = self.entries.next() else {
            return Ok(None);
        };
        self.pending = Some(value);
        seed.deserialize(key.into_deserializer()).map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'s>>(&mut self, seed: V) -> Result<V::Value, Error> {
        match self.pending.take() {
            Some(Field::Text(id)) => seed.deserialize(Identifier(id)),
            Some(Field::Data(value)) => seed
                .deserialize(value)
                .map_err(|error| Error::caused_by(0..0, error)),
            Some(Field::Tagged(value)) => seed
                .deserialize(value)
                .map_err(|error| Error::caused_by(0..0, error)),
            Some(Field::Nodes(schema, nodes)) => {
                let rows = nodes.into_iter().map(|node| record(node.fields(schema)));
                seed.deserialize(SeqDeserializer::new(rows))
            }
            Some(Field::Edges(schema, edges)) => {
                let rows = edges.into_iter().map(|edge| record(edge.fields(schema)));
                seed.deserialize(SeqDeserializer::new(rows))
            }
            None => Err(serde::de::Error::custom(
                "expected a field name before its value",
            )),
        }
    }
}

// A host can wrap an ID in a domain type, borrow it, or take an owned copy.
struct Identifier<'s>(&'s str);

impl<'de> Deserializer<'de> for Identifier<'de> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_borrowed_str(self.0)
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_enum(BorrowedStrDeserializer::new(self.0))
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

// Feed Serde the externally tagged variant directly. There is no need to
// allocate a single-entry JSON map or copy its schema-owned key for each item.
struct Tagged(&'static str, Value);

impl<'de> Deserializer<'de> for Tagged {
    type Error = serde_json::Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_map(MapDeserializer::new(std::iter::once((self.0, self.1))))
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        let fields = MapDeserializer::new(std::iter::once((self.0, self.1)));
        visitor.visit_enum(MapAccessDeserializer::new(fields))
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_some(self)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct newtype_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}
