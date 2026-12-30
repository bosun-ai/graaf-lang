//! A reader can inspect a derived or a loaded schema without copying its names.
use crate::{EdgeVariant, Payload, SchemaInfo};
use serde::Serialize;

/// A variant in the language and its Serde field on the wire.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Kind {
    /// Name that follows the colon in a node declaration.
    pub name: &'static str,
    /// Serde tag used to encode the variant.
    pub field: &'static str,
    /// Whether this variant takes no payload.
    pub unit: bool,
    /// Shape of the data after the name.
    pub payload: crate::Payload,
    /// Field supplied between parentheses before a record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub positional: Option<Positional<'static>>,
    /// Help text taken from the Rust variant’s documentation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<&'static str>,
    /// Alternative tags accepted by Serde when reading this variant.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub aliases: &'static [&'static str],
    /// Compatibility flag. A derived node kind always sets this to `false`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub route_only: bool,
}

/// The field that can precede a record in parentheses.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Positional<'a> {
    /// Serialized field name.
    pub field: &'a str,
    /// Other spellings accepted on input.
    pub aliases: &'a [&'a str],
}

/// A record that offers a positional shorthand.
pub trait Record {
    /// Mapping from the argument to the serialized record.
    const POSITIONAL: Positional<'static>;
}

/// A node or arrow kind and how its payload is written.
pub trait Tag {
    /// Public name in a Graaf document.
    fn name(&self) -> &str;
    /// Serde tag for this kind.
    fn field(&self) -> &str {
        self.name()
    }
    /// Whether to read a unit, scalar or record.
    fn payload(&self) -> Payload;
    /// The record field that accepts a single argument before the settings.
    fn positional(&self) -> Option<Positional<'_>> {
        None
    }
    /// Whether the short dot spelling is legal.
    fn supports_dot(&self) -> bool {
        false
    }
}

/// The vocabulary shared by derived and file-defined schemas.
///
/// Names may be borrowed from an owned schema. A derived schema borrows
/// its enum tables directly. Check both endpoints together because the
/// same arrow name may allow several distinct pairs.
///
/// ```
/// use graaf_schema::Vocabulary;
/// fn allows<V: Vocabulary>(schema: &V, name: &str, from: &str, to: &str) -> bool {
///     schema.arrow(name).is_some_and(|arrow| schema.accepts(arrow, Some(from), to))
/// }
/// ```
pub trait Vocabulary {
    /// Description of one allowed node kind.
    type Kind: Tag;
    /// Description of one allowed arrow.
    type Arrow: Tag;
    /// Graph name before the opening brace.
    fn name(&self) -> &str;
    /// Find a node kind by its Graaf name.
    fn kind(&self, name: &str) -> Option<&Self::Kind>;
    /// Find an arrow by its Graaf name.
    fn arrow(&self, name: &str) -> Option<&Self::Arrow>;
    /// List each compatible arrow once, in declaration order.
    fn edge_names<'a>(
        &'a self,
        from: Option<&'a str>,
        to: Option<&'a str>,
    ) -> impl Iterator<Item = &'a str>;
    /// Check an arrow against the known endpoints.
    fn accepts(&self, arrow: &Self::Arrow, source: Option<&str>, target: &str) -> bool;
}

impl Tag for Kind {
    fn positional(&self) -> Option<Positional<'_>> {
        self.positional
    }
    fn name(&self) -> &str {
        self.name
    }
    fn field(&self) -> &str {
        self.field
    }
    fn payload(&self) -> Payload {
        self.payload
    }
}

impl Tag for EdgeVariant {
    fn name(&self) -> &str {
        self.name
    }
    fn field(&self) -> &str {
        self.field
    }
    fn payload(&self) -> Payload {
        self.payload
    }
    fn supports_dot(&self) -> bool {
        self.supports_dot()
    }
}

impl Vocabulary for SchemaInfo {
    type Kind = Kind;
    type Arrow = EdgeVariant;
    fn name(&self) -> &str {
        self.name
    }

    fn kind(&self, name: &str) -> Option<&Kind> {
        self.kinds.iter().find(|k| k.name == name)
    }

    fn arrow(&self, name: &str) -> Option<&EdgeVariant> {
        self.ports.iter().find(|k| k.name == name)
    }

    fn edge_names<'a>(
        &'a self,
        from: Option<&'a str>,
        to: Option<&'a str>,
    ) -> impl Iterator<Item = &'a str> {
        self.suggest_edges(from, to)
            .map(|edge| -> &'a str { edge.name })
    }

    fn accepts(&self, arrow: &EdgeVariant, source: Option<&str>, target: &str) -> bool {
        source.is_none_or(|name| arrow.accepts_source(name)) && arrow.accepts_target(target)
    }
}
