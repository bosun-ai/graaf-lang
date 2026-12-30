//! Project the root Serde record without constructing arrays for graph members.
//! The record may be flattened, and the fields can arrive in any order.
//! Each traversal selects disjoint values, so ordinary derives encode each
//! payload exactly once. A row is consumed before requesting its successor.
use crate::{Error, field::path_for};
use graaf_schema::Segment;
use graaf_schema::Segment::{Field, Index};
use graaf_schema::{GraphSchema, SchemaInfo};
use serde::ser::{
    self, Impossible, Serialize, SerializeMap, SerializeSeq, SerializeStruct, Serializer,
};
use serde_json::{Map, Value};
use std::fmt;

/// Project a Rust graph's ordinary fields and entry point without its rows.
///
/// This host hook reads Serde field names, including flattened records.
/// Editors can compare these fields and then visit the nodes and edges
/// individually, keeping only one pair of rows in memory at a time.
///
/// ```
/// use graaf::GraphSchema;
/// use serde::Serialize;
///
/// # #[cfg(feature = "syntax")]
/// fn has_title<G: GraphSchema + Serialize>(graph: &G) -> Result<bool, graaf_format::Error> {
///     Ok(graaf_format::graph_fields(graph)?.contains_key("title"))
/// }
/// ```
///
/// # Errors
///
/// Return an [`Error`] if the record or a field fails to serialize.
pub fn graph_fields<G: GraphSchema + Serialize>(graph: &G) -> Result<Map<String, Value>, Error> {
    let mut fields = Map::new();
    let mut projection = Projection::new(Part::Metadata {
        schema: &G::SCHEMA,
        fields: &mut fields,
    });
    graph.serialize(&mut projection)?;
    Ok(fields)
}

pub(super) fn each(
    graph: &impl Serialize,
    field: &'static str,
    expected: usize,
    mut emit: impl FnMut(usize, Value) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut projection = Projection::new(Part::Rows {
        field,
        emit: &mut emit,
    });
    graph.serialize(&mut projection)?;
    if projection.index != expected {
        return Err(
            Error::new(0..0, format!("expected {expected} serialized rows"))
                .at(&Segment::path(&[Field(field)])),
        );
    }
    Ok(())
}

enum Part<'a> {
    Metadata {
        schema: &'a SchemaInfo,
        fields: &'a mut Map<String, Value>,
    },
    Rows {
        field: &'static str,
        emit: &'a mut dyn FnMut(usize, Value) -> Result<(), Error>,
    },
}

struct Projection<'a> {
    part: Part<'a>,
    key: Option<String>,
    in_list: bool,
    index: usize,
}

impl<'a> Projection<'a> {
    fn new(part: Part<'a>) -> Self {
        Self {
            part,
            key: None,
            in_list: false,
            index: 0,
        }
    }

    fn field<T: Serialize + ?Sized>(&mut self, key: &str, value: &T) -> Result<(), Error> {
        match &mut self.part {
            Part::Metadata { schema, fields } if key != schema.nodes && key != schema.edges => {
                let v =
                    encode(value).map_err(|error| error.under(&Segment::path(&[Field(key)])))?;
                fields.insert(key.into(), v);
            }
            Part::Rows { field, .. } if key == *field => {
                self.in_list = true;
                value
                    .serialize(&mut *self)
                    .map_err(|error| error.at(&Segment::path(&[Field(key)])))?;
                self.in_list = false;
            }
            _ => {}
        }
        Ok(())
    }

    fn expected(&self) -> Error {
        Error::new(
            0..0,
            if self.in_list {
                "expected a list"
            } else {
                "expected a graph record"
            },
        )
    }
}

fn encode<T: Serialize + ?Sized>(value: &T) -> Result<Value, Error> {
    serde_path_to_error::serialize(value, serde_json::value::Serializer).map_err(|error| {
        let path = path_for(error.path(), &graaf_schema::FieldSet::Plain);
        Error::caused_by(0..0, error.into_inner()).at(&path)
    })
}

impl ser::Error for Error {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self::new(0..0, message.to_string())
    }
}

impl SerializeStruct for &mut Projection<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        self.field(key, value)
    }
    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

impl SerializeMap for &mut Projection<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Error> {
        let Value::String(name) = encode(key)? else {
            return Err(Error::new(0..0, "expected a graph field name"));
        };
        self.key = Some(name);
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        let name = self
            .key
            .take()
            .ok_or_else(|| Error::new(0..0, "missing graph field name"))?;
        self.field(&name, value)
    }
    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

impl SerializeSeq for &mut Projection<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        let Part::Rows { field, emit } = &mut self.part else {
            return Err(self.expected());
        };
        let index = self.index;
        encode(value)
            .and_then(|v| emit(index, v))
            .map_err(|e| e.under(&Segment::path(&[Field(field), Index(index)])))?;
        self.index += 1;
        Ok(())
    }
    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

// Serde encodes arrays, tuples and tuple structs with the same row semantics.
impl ser::SerializeTuple for &mut Projection<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        SerializeSeq::serialize_element(self, value)
    }
    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}
impl ser::SerializeTupleStruct for &mut Projection<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        SerializeSeq::serialize_element(self, value)
    }
    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

// Primitive data belongs inside a record. Only the graph and its two collections
// are projected here. serde_json handles the actual field and member payloads.
macro_rules! unsupported {
    ($($method:ident($($ty:ty),*)),* $(,)?) => {$(
        fn $method(self,$(_:$ty),*)->Result<(),Error>{Err(self.expected())}
    )*};
}

impl Serializer for &mut Projection<'_> {
    type Ok = ();
    type Error = Error;
    type SerializeSeq = Self;
    type SerializeTuple = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Impossible<(), Error>;
    type SerializeMap = Self;
    type SerializeStruct = Self;
    type SerializeStructVariant = Impossible<(), Error>;

    fn serialize_map(self, _: Option<usize>) -> Result<Self, Error> {
        if self.in_list {
            Err(self.expected())
        } else {
            Ok(self)
        }
    }
    fn serialize_struct(self, _: &'static str, len: usize) -> Result<Self, Error> {
        self.serialize_map(Some(len))
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Self, Error> {
        if self.in_list {
            Ok(self)
        } else {
            Err(self.expected())
        }
    }
    fn serialize_tuple(self, len: usize) -> Result<Self, Error> {
        self.serialize_seq(Some(len))
    }
    fn serialize_tuple_struct(self, _: &'static str, len: usize) -> Result<Self, Error> {
        self.serialize_seq(Some(len))
    }
    fn serialize_some<T: Serialize + ?Sized>(self, v: &T) -> Result<(), Error> {
        v.serialize(self)
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        v: &T,
    ) -> Result<(), Error> {
        v.serialize(self)
    }

    unsupported! {
        serialize_bool(bool), serialize_i8(i8), serialize_i16(i16), serialize_i32(i32),
        serialize_i64(i64), serialize_i128(i128), serialize_u8(u8), serialize_u16(u16),
        serialize_u32(u32), serialize_u64(u64), serialize_u128(u128), serialize_f32(f32),
        serialize_f64(f64), serialize_char(char), serialize_str(&str), serialize_bytes(&[u8]),
        serialize_none(), serialize_unit(), serialize_unit_struct(&'static str),
        serialize_unit_variant(&'static str,u32,&'static str),
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<(), Error> {
        Err(self.expected())
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleVariant, Error> {
        Err(self.expected())
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStructVariant, Error> {
        Err(self.expected())
    }
}
