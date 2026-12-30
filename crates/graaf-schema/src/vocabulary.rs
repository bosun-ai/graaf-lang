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
    pub positional: Option<Positional>,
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
pub struct Positional {
    /// Serialized field name.
    pub field: &'static str,
    /// Other spellings accepted on input.
    pub aliases: &'static [&'static str],
}

/// A record that offers a positional shorthand.
pub trait Record {
    /// Mapping from the argument to the serialized record.
    const POSITIONAL: Positional;
}
