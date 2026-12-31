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

/// One edge in one parsed revision, including an individual parallel edge.
///
/// Select it with [`Document::edge`]. A handle from a different parse or a
/// previous edit is stale, even if the two documents have identical text.
#[derive(Debug, Clone)]
pub struct Occurrence {
    revision: Arc<()>,
    pub(crate) index: usize,
}

/// Source text, a checked graph and its locations for one immutable revision.
///
/// Read with [`Self::parse`]. Use [`Self::edit`] to change individual fields
/// or connections, or [`Self::preview`] to reconcile a complete graph.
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
    /// Read a document into an editable revision.
    ///
    /// `path` labels diagnostics. The text comes from `source` and the decoded
    /// graph must own its data. A successful edit returns a new document.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::{Edge, GraphSchema, Node, NodeKind};
    /// use graaf_edit::Document;
    /// use serde::{Deserialize, Serialize};
    ///
    /// #[derive(GraphSchema, Deserialize, Serialize)]
    /// struct Map {
    ///     #[graaf(nodes)] stops: Vec<Stop>,
    ///     #[graaf(edges)] routes: Vec<Route>,
    /// }
    /// #[derive(Node, Deserialize, Serialize)]
    /// struct Stop {
    ///     #[graaf(id)] id: String,
    ///     #[graaf(kind)] kind: Place,
    /// }
    /// #[derive(NodeKind, Deserialize, Serialize)]
    /// enum Place { Park, Pier }
    /// #[derive(Edge, Deserialize, Serialize)]
    /// struct Route {
    ///     #[graaf(from)] from: String,
    ///     #[graaf(to)] to: String,
    /// }
    ///
    /// let source = "Map { lake: Park dock: Pier lake -> dock } // keep";
    /// let doc = Document::<Map>::parse("city.graaf", source)?;
    /// let mut edit = doc.edit();
    /// edit.rename("dock", "pier")?;
    /// let next = edit.apply()?;
    ///
    /// assert_eq!(doc.source(), source);
    /// assert_eq!(next.source(), "Map { lake: Park pier: Pier lake -> pier } // keep");
    /// let range = next.locations()["routes[0].to"].clone();
    /// assert_eq!(&next.source()[range], "pier");
    /// assert_eq!(&next.source()[next.syntax().arrows[0].clone()], "->");
    /// # Ok::<(), graaf_edit::EditError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Return [`EditError`] with the document path for malformed syntax,
    /// incompatible data or a failed graph rule.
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

    /// Borrow the exact text of this revision, including comments and line endings.
    pub fn source(&self) -> &str {
        &self.source
    }
    /// Borrow the graph checked against this revision’s text.
    pub fn checked(&self) -> &Checked<G> {
        &self.checked
    }
    /// Map serialized paths to UTF-8 byte ranges in [`Self::source`].
    pub fn locations(&self) -> &SourceMap {
        &self.fields
    }

    /// Borrow the tokens and comment ranges that belong to this exact revision.
    ///
    /// Offsets are UTF-8 bytes in [`Self::source`]. Unlike the location of a
    /// whole edge, its arrow range excludes the two endpoints.
    pub fn syntax(&self) -> &Syntax {
        &self.syntax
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

    /// Select the edge at a zero-based position in declaration order.
    ///
    /// Use this handle to [disconnect](Edit::disconnect), replace or split
    /// one edge. For `a -> b -> c`, positions `0` and `1` select different
    /// arrows if these are the first edges in the document.
    ///
    /// # Errors
    ///
    /// Return [`EditError::Conflict`] if the position is outside this revision.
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

    /// Start a group of changes against this revision.
    ///
    /// All paths and selections refer to this document. Call [`Edit::apply`]
    /// to check the changes together and obtain a new document.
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

    pub(crate) fn comments(&self) -> impl Iterator<Item = &str> {
        self.syntax
            .comments
            .iter()
            .map(|r| &self.source()[r.clone()])
    }

    pub(crate) fn newline(&self) -> &'static str {
        if self.source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        }
    }
}
