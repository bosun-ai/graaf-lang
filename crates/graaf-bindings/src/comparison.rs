use crate::{diagnostic::Diagnostic, policy::PolicyClaim};
use graaf::{Checked, GraphSchema, diff};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// An explicit node ID change from one checked revision to the next.
#[derive(Deserialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Rename {
    from: String,
    to: String,
}

/// Changes, policy decisions and a readable summary from the same comparison.
#[derive(Serialize)]
#[cfg_attr(feature = "generate", derive(schemars::JsonSchema))]
pub(crate) struct Comparison<'a> {
    #[serde(flatten)]
    result: diff::Comparison<'a>,
    summary: String,
    is_empty: bool,
}

impl<'a> From<diff::Comparison<'a>> for Comparison<'a> {
    fn from(comparison: diff::Comparison<'a>) -> Self {
        Self {
            summary: comparison.to_string(),
            is_empty: comparison.is_empty(),
            result: comparison,
        }
    }
}

fn revisions<G: GraphSchema>(
    file: &str,
    before: G,
    after: G,
) -> Result<(Checked<G>, Checked<G>), Diagnostic> {
    let check = |graph, side: &str| {
        Checked::new(graph).map_err(|error| Diagnostic::rule(file, error.under(side.to_owned())))
    };
    Ok((check(before, "before")?, check(after, "after")?))
}

pub(crate) fn compare<'a, G: GraphSchema + Serialize>(
    file: &str,
    before: G,
    after: G,
    renames: &[Rename],
    claims: &'a [PolicyClaim],
) -> Result<Comparison<'a>, Diagnostic> {
    let (left, right) = revisions(file, before, after)?;
    let names: Vec<_> = renames
        .iter()
        .map(|name| diff::Rename {
            from: &name.from,
            to: &name.to,
        })
        .collect();
    let questions: Vec<_> = claims.iter().map(PolicyClaim::borrow).collect();
    diff::compare(&left, &right, &names, &questions)
        .map(Comparison::from)
        .map_err(|e| Diagnostic::comparison(file, e))
}

pub(crate) fn compare_by<G: GraphSchema + Serialize>(
    file: &str,
    before: G,
    after: G,
    identity: &str,
) -> Result<Comparison<'static>, Diagnostic>
where
    G::Node: Serialize,
{
    let (left, right) = revisions(file, before, after)?;
    // The Rust comparison reports missing and repeated keys at the offending node.
    diff::compare_by(&left, &right, |node| {
        serde_json::to_value(node)
            .ok()
            .and_then(|value| {
                value
                    .pointer(identity)
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_default()
    })
    .map(Comparison::from)
    .map_err(|e| Diagnostic::comparison(file, e))
}
