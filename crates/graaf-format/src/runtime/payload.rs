use super::{
    definition::{Fields, Kind, Relation, Shape},
    scalar::Scalar,
};
use crate::{Error, Segment, de::Object, vocabulary::Tag};
use serde::{Serialize, Serializer};
use serde_json::Value;

/// Data attached to a node or arrow, checked against its declaration.
/// Record keys borrow their spelling from the schema. Each row owns only
/// its values and a compact list of field references.
#[derive(Debug, PartialEq)]
pub enum Payload<'s> {
    /// A bare kind or arrow.
    Unit,
    /// One value in parentheses.
    Scalar(Value),
    /// Required fields in name order. An empty record still prints as `{}`.
    Record(Box<[(&'s str, Value)]>),
}

impl Serialize for Payload<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Unit => serializer.serialize_unit(),
            Self::Scalar(v) => v.serialize(serializer),
            Self::Record(fields) => serializer.collect_map(fields.iter().map(|(k, v)| (*k, v))),
        }
    }
}

impl<'s> Payload<'s> {
    /// Borrow a named field, or return `None` if it is absent or this is not a record.
    ///
    /// ```
    /// # use graaf_format::runtime::Schema;
    /// let schema = Schema::from_str_at("log.schema.graaf",
    ///     r#"Schema { name: "Log" Event: Record { at: "u64" } }"#)?;
    /// let log = schema.parse("log.graaf", "Log { start: Event { at: 5 } }")?;
    /// assert_eq!(log.nodes()[0].payload.get("at"), Some(&5.into()));
    /// # Ok::<(), graaf_format::Error>(())
    /// ```
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        let Self::Record(fields) = self else {
            return None;
        };
        let i = fields.binary_search_by_key(&key, |(k, _)| *k).ok()?;
        Some(&fields[i].1)
    }

    fn scalar(value: Value, ty: Scalar) -> Result<Self, Error> {
        check(&value, ty)?;
        Ok(Self::Scalar(value))
    }

    fn record(value: Value, fields: &'s Fields) -> Result<Self, Error> {
        let Value::Object(mut map) = value else {
            return Err(Error::new(0..0, "expected a record"));
        };
        if let Some(key) = map.keys().find(|k| !fields.contains_key(*k)) {
            return Err(unknown(key));
        }
        let mut row = Vec::with_capacity(fields.len());
        for (key, ty) in fields {
            let path = || Segment::path(&[Segment::Key(key)]);
            let value = map
                .remove(key)
                .ok_or_else(|| Error::new(0..0, format!("missing field `{key}`")).at(&path()))?;
            check(&value, *ty).map_err(|e| e.at(&path()))?;
            row.push((key.as_str(), value));
        }
        Ok(Self::Record(row.into_boxed_slice()))
    }
}

pub(super) fn reject_metadata(fields: &Object) -> Result<(), Error> {
    if let Some(key) = fields.keys().next() {
        return Err(unknown(key));
    }
    Ok(())
}

fn unknown(key: &str) -> Error {
    Error::new(0..0, format!("unknown field `{key}`")).at(&Segment::path(&[Segment::Key(key)]))
}

fn check(value: &Value, ty: Scalar) -> Result<(), Error> {
    if ty.accepts(value) {
        Ok(())
    } else {
        Err(Error::new(0..0, format!("expected {}", ty.name())))
    }
}

impl Kind {
    pub(super) fn decode(&self, value: Value) -> Result<Payload<'_>, Error> {
        match &self.definition {
            Shape::Unit => Ok(Payload::Unit),
            Shape::Node(ty) => Payload::scalar(value, *ty),
            Shape::Record(fields) => Payload::record(value, fields),
        }
        .map_err(|e| e.under(&self.name))
    }
}

impl Relation {
    pub(super) fn decode(&self, value: Value) -> Result<Payload<'_>, Error> {
        match self.value {
            Some(ty) => Payload::scalar(value, ty),
            None => Payload::record(value, &self.fields),
        }
        .map_err(|e| e.under(self.name()))
    }
}
