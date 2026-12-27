use thiserror::Error;

/// A bad identity mapping or incompatible host representation.
#[derive(Debug, Error)]
#[error("{path}: {message}")]
pub struct Error {
    path: String,
    message: String,
    #[source]
    source: Option<serde_json::Error>,
}

impl Error {
    pub(crate) fn at(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
            source: None,
        }
    }

    pub(crate) fn encode(side: &str, error: serde_path_to_error::Error<serde_json::Error>) -> Self {
        let field = error.path().to_string();
        let path = if field == "." {
            side.to_owned()
        } else {
            format!("{side}.{field}")
        };
        Self {
            path,
            message: error.inner().to_string(),
            source: Some(error.into_inner()),
        }
    }

    /// The failing rename or field, qualified by the revision when appropriate.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }
}
