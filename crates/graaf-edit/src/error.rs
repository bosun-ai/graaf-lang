use std::path::PathBuf;

/// A rejected edit leaves the previous revision intact.
#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error(transparent)]
    Graph(#[from] graaf_format::Error),
    #[error("{document}: {path}: {reason}")]
    Conflict {
        document: PathBuf,
        path: String,
        reason: &'static str,
    },
    #[error("{document}: {path}: {source}")]
    Data {
        document: PathBuf,
        path: String,
        #[source]
        source: serde_json::Error,
    },
}
