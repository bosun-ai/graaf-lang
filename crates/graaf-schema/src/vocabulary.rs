use serde::Serialize;

/// A variant in the language and its Serde field on the wire.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Kind {
    pub name: &'static str,
    pub field: &'static str,
    pub unit: bool,
    pub payload: crate::Payload,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<&'static str>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub aliases: &'static [&'static str],
    /// This label controls routing but is not a result a node can require.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub route_only: bool,
}
