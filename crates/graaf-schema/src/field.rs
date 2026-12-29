//! Compact declarations are a property of the map's Rust value type.
use serde::{Serialize, Serializer, ser::SerializeMap};

/// A value that can be written as `Type`, `Type?` or `Type = value`.
/// Derive this on the record stored in a map. Serde owns its field names.
pub trait Field {
    /// Names used to read and write the three parts of a compact declaration.
    const DECLARATION: Declaration;
}

/// Expose declarations from a record used with `#[serde(flatten)]`.
/// A graph already discovers its own fields through `GraphSchema`.
pub trait Fields {
    /// Maps that support declarations, including those from flattened records.
    const FIELDS: FieldSet;
}

/// The serialized members represented by the three parts of a declaration.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Declaration {
    /// Serialized field for the type name, such as `Pixels`.
    #[serde(rename = "type")]
    pub ty: &'static str,
    /// Boolean field set to `true` for a bare type and `false` for `?` or `=`.
    pub required: &'static str,
    /// Field for the value after `=`, if supplied.
    pub default: &'static str,
    /// Input aliases also belong to the declaration when reading metadata.
    #[serde(skip)]
    pub aliases: &'static [&'static str],
}

impl Declaration {
    /// Whether a metadata key would overwrite a member of this declaration.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::Declaration;
    ///
    /// let fields = Declaration {
    ///     ty: "unit", required: "mandatory", default: "fallback", aliases: &["kind"],
    /// };
    /// assert!(fields.is_reserved("kind"));
    /// assert!(!fields.is_reserved("description"));
    /// ```
    #[must_use]
    pub fn is_reserved(&self, key: &str) -> bool {
        [self.ty, self.required, self.default].contains(&key) || self.aliases.contains(&key)
    }
}

/// The Serde names and shorthand supported by one map on the graph.
#[derive(Clone, Copy, Debug)]
pub struct DeclaredMap {
    /// Name used for printing, completion and source paths.
    pub output: &'static str,
    /// Name accepted by the host's deserializer.
    pub input: &'static str,
    /// How each map value stores its type, required flag and default.
    pub declaration: &'static Declaration,
    aliases: &'static [&'static str],
}

/// A static view of the declarations available on a graph or flattened record.
#[derive(Clone, Copy, Debug)]
pub enum FieldSet {
    #[doc(hidden)]
    Plain,
    #[doc(hidden)]
    Map(DeclaredMap),
    #[doc(hidden)]
    Record(&'static [Self]),
}

impl FieldSet {
    /// Record the Serde names of a declaration map during derive expansion.
    /// An ordinary field without a declaration contributes no map.
    #[doc(hidden)]
    #[must_use]
    pub const fn named(
        output: &'static str,
        input: &'static str,
        aliases: &'static [&'static str],
        declaration: Option<&'static Declaration>,
    ) -> Self {
        match declaration {
            Some(declaration) => Self::Map(DeclaredMap {
                output,
                input,
                declaration,
                aliases,
            }),
            None => Self::Plain,
        }
    }

    /// Resolve a serialized name, input name or alias to its declared map.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{Field, Fields};
    /// use std::collections::BTreeMap;
    ///
    /// #[derive(Field)]
    /// struct Limit {
    ///     #[graaf(ty)] unit: String,
    ///     #[graaf(required)] enforced: bool,
    ///     #[graaf(default)] ceiling: Option<u16>,
    /// }
    ///
    /// #[derive(Fields)]
    /// struct Settings {
    ///     #[serde(alias = "caps")]
    ///     limits: BTreeMap<String, Limit>,
    /// }
    ///
    /// let map = Settings::FIELDS.resolve("caps").unwrap();
    /// assert_eq!(map.output, "limits");
    /// assert_eq!(map.declaration.ty, "unit");
    /// ```
    #[must_use]
    pub fn resolve(&self, name: &str) -> Option<&DeclaredMap> {
        match self {
            Self::Map(field)
                if field.output == name || field.input == name || field.aliases.contains(&name) =>
            {
                Some(field)
            }
            Self::Record(fields) => fields.iter().find_map(|field| field.resolve(name)),
            _ => None,
        }
    }

    fn write<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        match self {
            Self::Plain => {}
            Self::Map(field) => map.serialize_entry(field.output, field.declaration)?,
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
