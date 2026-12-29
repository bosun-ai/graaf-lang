use crate::{Requirement, Violation};
use serde::{Deserialize, Serialize, Serializer};
use std::str::FromStr;

/// One or more facts that must all hold on every arrival.
///
/// An individual requirement serializes as `"review.pass"`. Several
/// requirements serialize as a list, in the order you supply them.
///
/// # Examples
///
/// ```
/// use graaf::{Requirement, Requirements};
///
/// let checks = Requirements::try_from(vec![
///     Requirement::new("review", "pass")?,
///     Requirement::new("test", "pass")?,
/// ])?;
/// assert_eq!(checks.as_ref().len(), 2);
/// assert!(Requirements::try_from(Vec::<Requirement>::new()).is_err());
/// # Ok::<(), graaf::Violation>(())
/// ```
#[derive(Clone, Debug, Eq, Hash, PartialEq, Deserialize)]
#[serde(try_from = "Clause")]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schemars",
    schemars(
        with = "Clause",
        description = "One or more facts that must all hold on every arrival.\n\n\
            Write one requirement as `\"review.pass\"` and several as a list."
    )
)]
pub struct Requirements(Box<[Requirement]>);

#[derive(Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
enum Clause {
    One(Requirement),
    All(#[cfg_attr(feature = "schemars", schemars(length(min = 1)))] Vec<Requirement>),
}

impl TryFrom<Clause> for Requirements {
    type Error = Violation;

    fn try_from(clause: Clause) -> Result<Self, Violation> {
        match clause {
            Clause::One(fact) => Ok(fact.into()),
            Clause::All(facts) => facts.try_into(),
        }
    }
}

impl TryFrom<Vec<Requirement>> for Requirements {
    type Error = Violation;

    fn try_from(facts: Vec<Requirement>) -> Result<Self, Violation> {
        if facts.is_empty() {
            Err(Violation::at("requires", "expected at least one fact"))
        } else {
            Ok(Self(facts.into()))
        }
    }
}

impl From<Requirement> for Requirements {
    fn from(fact: Requirement) -> Self {
        Self(Box::new([fact]))
    }
}

impl FromStr for Requirements {
    type Err = Violation;

    fn from_str(value: &str) -> Result<Self, Violation> {
        value.parse::<Requirement>().map(Into::into)
    }
}

impl AsRef<[Requirement]> for Requirement {
    fn as_ref(&self) -> &[Self] {
        std::slice::from_ref(self)
    }
}

impl AsRef<[Requirement]> for Requirements {
    fn as_ref(&self) -> &[Requirement] {
        &self.0
    }
}

impl AsMut<[Requirement]> for Requirements {
    fn as_mut(&mut self) -> &mut [Requirement] {
        &mut self.0
    }
}

impl Serialize for Requirements {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.as_ref() {
            [one] => one.serialize(serializer),
            many => many.serialize(serializer),
        }
    }
}
