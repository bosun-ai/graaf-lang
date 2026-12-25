use serde::Serialize;

/// A variant in the language and its Serde field on the wire.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Kind {
    pub name: &'static str,
    pub field: &'static str,
    pub unit: bool,
    /// This label controls routing but is not a result a node can require.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub route_only: bool,
}
