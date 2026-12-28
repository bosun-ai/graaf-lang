use crate::{Edit, EditError};
use graaf_core::Checked;
use graaf_format::{SourceMap, Syntax};
use graaf_schema::GraphSchema;
use graaf_schema::Segment;
use graaf_schema::Segment::{Field, Index};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    ops::Range,
    path::{Path, PathBuf},
    sync::Arc,
};

/// An edge position belongs to exactly one parsed revision, even for equal parallel links.
#[derive(Debug, Clone)]
pub struct Occurrence {
    revision: Arc<()>,
    pub(crate) index: usize,
}

/// An immutable checked revision. Edits produce a new document.
#[derive(Debug)]
pub struct Document<G> {
    pub(crate) file: PathBuf,
    source: String,
    checked: Checked<G>,
    revision: Arc<()>,
    pub(crate) fields: SourceMap,
    pub(crate) syntax: Syntax,
}

impl<G: GraphSchema> Document<G> {
    /// Keep a source buffer and its checked, owned graph together.
    ///
    /// # Errors
    /// Invalid syntax, incompatible payloads and rule violations include the document path.
    pub fn parse(path: impl AsRef<Path>, source: impl Into<String>) -> Result<Self, EditError>
    where
        G: DeserializeOwned,
    {
        let path = path.as_ref();
        let file = if path.as_os_str().is_empty() {
            PathBuf::from("<memory>")
        } else {
            path.to_owned()
        };
        let source = source.into();
        let (checked, fields, syntax) =
            graaf_format::with_syntax(&source).map_err(|e| e.in_document(&file))?;
        Ok(Self {
            file,
            source,
            checked,
            revision: Arc::new(()),
            fields,
            syntax,
        })
    }

    pub fn source(&self) -> &str {
        &self.source
    }
    pub fn checked(&self) -> &Checked<G> {
        &self.checked
    }
    pub fn locations(&self) -> &SourceMap {
        &self.fields
    }

    /// Whether a full rewrite could remove authored comments.
    pub fn has_comments(&self) -> bool {
        !self.syntax.comments.is_empty()
    }

    /// Hand a checked revision to the host without cloning or parsing it again.
    /// The returned locations refer to the returned text. Edit handles expire here.
    pub fn into_parts(self) -> (String, Checked<G>, SourceMap) {
        (self.source, self.checked, self.fields)
    }

    /// Select a connection by its original position.
    ///
    /// # Errors
    /// Fails for a missing connection.
    pub fn edge(&self, index: usize) -> Result<Occurrence, EditError> {
        if index >= self.checked.graph().edges().len() {
            return Err(self.conflict(
                Segment::path(&[Field(G::SCHEMA.edges), Index(index)]),
                "unknown connection",
            ));
        }
        Ok(Occurrence {
            revision: Arc::clone(&self.revision),
            index,
        })
    }

    pub fn edit(&self) -> Edit<'_, G> {
        Edit::new(self)
    }

    pub(crate) fn endpoint(&self, index: usize, field: &str) -> Result<Range<usize>, EditError> {
        self.span(&Segment::path(&[
            Field(G::SCHEMA.edges),
            Index(index),
            Field(field),
        ]))
    }

    /// A chain stores this target and the next source in the same token.
    pub(crate) fn shares_target(&self, index: usize) -> Result<bool, EditError> {
        let s = G::SCHEMA;
        let next = index + 1;
        Ok(next < self.checked.graph().edges().len()
            && self.endpoint(index, s.to)? == self.endpoint(next, s.from)?)
    }

    pub(crate) fn verify(&self, id: &Occurrence) -> Result<usize, EditError> {
        if !Arc::ptr_eq(&self.revision, &id.revision) {
            return Err(self.conflict(
                Segment::path(&[Field(G::SCHEMA.edges), Index(id.index)]),
                "stale connection",
            ));
        }
        Ok(id.index)
    }

    pub(crate) fn conflict(&self, path: impl Into<String>, reason: &'static str) -> EditError {
        EditError::Conflict {
            document: self.file.clone(),
            path: path.into(),
            reason,
        }
    }

    pub(crate) fn span(&self, path: &str) -> Result<Range<usize>, EditError> {
        self.fields
            .get(path)
            .cloned()
            .ok_or_else(|| self.conflict(path, "no syntax at this location"))
    }

    pub(crate) fn data(
        &self,
        path: &str,
        value: &(impl Serialize + ?Sized),
    ) -> Result<serde_json::Value, EditError> {
        serde_json::to_value(value).map_err(|source| EditError::Data {
            document: self.file.clone(),
            path: path.into(),
            source,
        })
    }

    pub(crate) fn newline(&self) -> &'static str {
        if self.source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        }
    }
}
