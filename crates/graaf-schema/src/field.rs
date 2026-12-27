//! Compact declarations are a property of the map's Rust value type.
use serde::{Serialize, Serializer, ser::SerializeMap};

/// A value that can be written as `Type`, `Type?` or `Type = value`.
/// Derive this on the record stored in a map. Serde owns its field names.
pub trait Field {
    const DECLARATION: Declaration;
}

/// Expose declarations from a record used with `#[serde(flatten)]`.
/// A graph already discovers its own fields through `GraphSchema`.
pub trait Fields {
    const FIELDS: FieldSet;
}

/// The serialized members represented by the three parts of a declaration.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Declaration {
    #[serde(rename = "type")]
    pub ty: &'static str,
    pub required: &'static str,
    pub default: &'static str,
    /// Input aliases also belong to the declaration when reading metadata.
    #[serde(skip)]
    pub aliases: &'static [&'static str],
}

impl Declaration {
    /// Whether a metadata key would overwrite a member of this declaration.
    #[must_use]
    pub fn is_reserved(&self, key: &str) -> bool {
        [self.ty, self.required, self.default].contains(&key) || self.aliases.contains(&key)
    }
}

/// A static view of the declarations available on a graph or flattened record.
#[derive(Clone, Copy, Debug)]
pub enum FieldSet {
    #[doc(hidden)]
    Plain,
    #[doc(hidden)]
    Map(&'static str, &'static [&'static str], &'static Declaration),
    #[doc(hidden)]
    Record(&'static [Self]),
}

impl FieldSet {
    #[doc(hidden)]
    #[must_use]
    pub const fn named(
        name: &'static str,
        aliases: &'static [&'static str],
        declaration: Option<&'static Declaration>,
    ) -> Self {
        match declaration {
            Some(info) => Self::Map(name, aliases, info),
            None => Self::Plain,
        }
    }

    /// Resolve a name or input alias to the output key and declaration syntax.
    #[must_use]
    pub fn resolve(&self, name: &str) -> Option<(&'static str, &'static Declaration)> {
        match self {
            Self::Map(key, aliases, info) if *key == name || aliases.contains(&name) => {
                Some((key, info))
            }
            Self::Record(fields) => fields.iter().find_map(|field| field.resolve(name)),
            _ => None,
        }
    }

    fn write<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        match self {
            Self::Plain => {}
            Self::Map(key, _, info) => map.serialize_entry(key, info)?,
            Self::Record(fields) => {
                for field in *fields {
                    field.write(map)?;
                }
            }
        }
        Ok(())
    }
}

impl Serialize for FieldSet {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        self.write(&mut map)?;
        map.end()
    }
}
