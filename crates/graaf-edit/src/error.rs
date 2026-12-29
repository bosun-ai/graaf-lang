use std::path::PathBuf;

/// A rejected edit leaves the previous revision intact.
#[derive(Debug, thiserror::Error)]
pub enum EditError {
    /// Reading, formatting or checking the document failed.
    #[error(transparent)]
    Graph(#[from] graaf_format::Error),
    /// The requested change conflicts with the selected revision.
    #[error("{document}: {path}: {reason}")]
    Conflict {
        /// Name given to the source document.
        document: PathBuf,
        /// Affected graph or field path.
        path: String,
        /// Why the edit cannot be applied, such as a stale edge handle.
        reason: &'static str,
    },
    /// Serde could not encode an edited value or a preview.
    #[error("{document}: {path}: {source}")]
    Data {
        /// Name given to the source document.
        document: PathBuf,
        /// Serialized path of the value Graaf tried to encode.
        path: String,
        /// Original serialization error.
        #[source]
        source: serde_json::Error,
    },
}
