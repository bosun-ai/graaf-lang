use crate::Violation;
use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};

/// The latest result required on every arrival at a node.
///
/// A single allocation holds both names. The graph resolves them against its
/// typed vocabulary and node IDs before the checked value becomes available.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Deserialize, Serialize)]
#[serde(try_from = "String")]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schemars",
    schemars(extend("pattern" = r"^[A-Za-z_][A-Za-z0-9_-]*\.[A-Za-z_][A-Za-z0-9_-]*$"))
)]
pub struct Requirement(Box<str>);

impl Requirement {
    /// Construct a reference from a producer ID and a port name.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::Requirement;
    ///
    /// let fact = Requirement::new("review", "pass")?;
    /// assert_eq!((fact.node(), fact.port()), ("review", "pass"));
    /// assert_eq!(fact, "review.pass".parse()?);
    /// assert!(Requirement::new("review", "pass.now").is_err());
    /// # Ok::<(), graaf::Violation>(())
    /// ```
    ///
    /// # Errors
    /// Both names must be Graaf identifiers.
    pub fn new(node: &str, port: &str) -> Result<Self, Violation> {
        format!("{node}.{port}").try_into()
    }

    /// The ID of the node that produces the required result.
    #[must_use]
    pub fn node(&self) -> &str {
        self.parts().0
    }

    /// The result required from the latest visit to the producer.
    #[must_use]
    pub fn port(&self) -> &str {
        self.parts().1
    }

    fn parts(&self) -> (&str, &str) {
        self.0.split_once('.').expect("checked node.port")
    }
}

impl TryFrom<String> for Requirement {
    type Error = Violation;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value
            .split_once('.')
            .is_some_and(|(node, port)| is_identifier(node) && is_identifier(port))
        {
            Ok(Self(value.into_boxed_str()))
        } else {
            Err(Violation::at("requires", "expected a node.port reference"))
        }
    }
}

impl FromStr for Requirement {
    type Err = Violation;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value.to_owned().try_into()
    }
}

impl fmt::Display for Requirement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Check whether a name can be written as a Graaf identifier.
///
/// The first character must be an ASCII letter or `_`. Later characters
/// may also be digits or `-`.
///
/// # Examples
///
/// ```
/// use graaf_schema::is_identifier;
///
/// assert!(is_identifier("build-2"));
/// assert!(!is_identifier("2build"));
/// assert!(!is_identifier("build.pass"));
/// ```
#[must_use]
pub fn is_identifier(value: &str) -> bool {
    value.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
