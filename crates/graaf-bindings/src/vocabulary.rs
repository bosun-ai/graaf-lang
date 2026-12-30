use crate::diagnostic::Diagnostic;
use graaf::{Declaration, EdgeVariant, Requirement, SchemaInfo};
use serde::Serialize;

pub(crate) fn arrow(
    schema: &SchemaInfo,
    file: &str,
    name: &str,
) -> Result<&'static EdgeVariant, Diagnostic> {
    schema
        .ports
        .iter()
        .find(|variant| variant.name == name)
        .ok_or_else(|| Diagnostic::new(file, "kind", "unknown edge kind"))
}

/// The input and output names of a map that accepts compact field declarations.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
pub(crate) struct DeclaredMap {
    input: &'static str,
    output: &'static str,
    declaration: &'static Declaration,
}

impl From<&graaf_schema::DeclaredMap> for DeclaredMap {
    fn from(map: &graaf_schema::DeclaredMap) -> Self {
        Self {
            input: map.input,
            output: map.output,
            declaration: map.declaration,
        }
    }
}

/// The producer ID and outcome name in a checked requirement.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
pub(crate) struct RequirementParts<'a> {
    node: &'a str,
    outcome: &'a str,
}

impl<'a> From<&'a Requirement> for RequirementParts<'a> {
    fn from(fact: &'a Requirement) -> Self {
        Self {
            node: fact.node(),
            outcome: fact.port(),
        }
    }
}
