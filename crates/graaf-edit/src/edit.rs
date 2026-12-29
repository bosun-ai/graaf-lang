use crate::{Document, EditError, edges::Change};
use graaf_format::{data_text, node_text};
use graaf_schema::Segment;
use graaf_schema::Segment::{Field, Index};
use graaf_schema::{Edge, GraphSchema, Node, is_identifier};
use serde::{Serialize, de::DeserializeOwned};
use std::{collections::BTreeMap, ops::Range};

/// A set of changes to one [`Document`].
///
/// Create it with [`Document::edit`]. Queue all the changes against the
/// original revision, then [apply them together](Self::apply). For example,
/// you can introduce a node and connect it before checking reachability.
pub struct Edit<'a, G> {
    pub(crate) doc: &'a Document<G>,
    replacements: Vec<(Range<usize>, String)>,
    pub(crate) edges: BTreeMap<usize, Change>,
}

impl<'a, G: GraphSchema> Edit<'a, G> {
    pub(crate) fn new(doc: &'a Document<G>) -> Self {
        Self {
            doc,
            replacements: Vec::new(),
            edges: BTreeMap::new(),
        }
    }

    pub(crate) fn replace(&mut self, span: Range<usize>, replacement: String) {
        self.replacements.push((span, replacement));
    }

    fn node(&self, id: &str) -> Result<usize, EditError> {
        self.doc
            .checked()
            .graph()
            .nodes()
            .iter()
            .position(|node| node.id() == id)
            .ok_or_else(|| {
                self.doc
                    .conflict(Segment::path(&[Field(G::SCHEMA.nodes)]), "unknown node")
            })
    }

    /// Rename a node and its entry, endpoint and requirement references.
    ///
    /// Other strings, including metadata and comments, are left alone.
    /// Use [`Self::set`] for references that only the host understands.
    /// See [`Document::parse`] for a complete rename.
    ///
    /// # Errors
    ///
    /// Return an error for an unknown node, an invalid new ID or an ID
    /// already in use by another node.
    pub fn rename(&mut self, old: &str, new: &str) -> Result<(), EditError> {
        let i = self.node(old)?;
        if old == new {
            return Ok(());
        }
        self.rename_node(i, new)?;
        let graph = self.doc.checked().graph();
        let s = G::SCHEMA;
        for (i, e) in graph.edges().iter().enumerate() {
            for (field, id) in [(s.from, e.source_id()), (s.to, e.target_id())] {
                if id == old {
                    self.replace(self.doc.endpoint(i, field)?, new.into());
                }
            }
        }
        Ok(())
    }

    // Preview already visits every connection, including rebindings.
    pub(crate) fn rename_node(&mut self, i: usize, new: &str) -> Result<(), EditError> {
        let graph = self.doc.checked().graph();
        let s = G::SCHEMA;
        let old = graph.nodes()[i].id();
        let at = Segment::path(&[Field(s.nodes), Index(i)]);
        if !is_identifier(new) || graph.nodes().iter().any(|n| n.id() == new) {
            return Err(self.doc.conflict(at, "invalid or duplicate node ID"));
        }
        let id = self
            .doc
            .span(&Segment::path(&[Field(s.nodes), Index(i), Field(s.id)]))?;
        let prefix = if new == "entry" && s.entry.is_some() && self.doc.span(&at)?.start == id.start
        {
            "node "
        } else {
            ""
        };
        self.replace(id, format!("{prefix}{new}"));
        if let Some(key) = s.entry
            && graph.entry() == Some(old)
        {
            self.replace(self.doc.span(&Segment::path(&[Field(key)]))?, new.into());
        }
        if let Some(key) = s.requires {
            for (i, node) in graph.nodes().iter().enumerate() {
                for (j, fact) in node.requirements().iter().enumerate() {
                    if fact.node() == old {
                        let path = Segment::path(&[Field(s.nodes), Index(i), Field(key)]);
                        let start = self
                            .doc
                            .fields
                            .get(&format!("{path}[{j}]"))
                            .or_else(|| self.doc.fields.get(&path))
                            .ok_or_else(|| self.doc.conflict(path, "missing reference"))?
                            .start;
                        self.replace(start..start + old.len(), new.into());
                    }
                }
            }
        }
        Ok(())
    }

    /// Replace a data value at a path in the serialized graph.
    ///
    /// Use [`Segment::Field`] for a serialized field name, [`Segment::Index`]
    /// for a list position and [`Segment::Key`] for a literal map key.
    /// The original path must exist. [`Self::apply`] checks the new value
    /// against the field type.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::GraphSchema;
    /// use graaf::Segment::{Field, Index, Key};
    /// use graaf_edit::{Edit, EditError};
    ///
    /// fn label<G: GraphSchema>(edit: &mut Edit<'_, G>) -> Result<(), EditError> {
    ///     edit.set(&[Field("stops"), Index(0), Field("labels"), Key("en.uk")], "Harbour")
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Return an error if the path is missing, serialization fails or the
    /// replacement conflicts with a compact declaration.
    pub fn set(
        &mut self,
        parts: &[Segment<'_>],
        value: &(impl Serialize + ?Sized),
    ) -> Result<(), EditError> {
        let path = Segment::path(parts);
        let value = self.doc.data(&path, value)?;
        self.set_value(&path, &value)
    }

    pub(crate) fn set_value(
        &mut self,
        path: &str,
        value: &serde_json::Value,
    ) -> Result<(), EditError> {
        let span = self.doc.span(path)?;
        let token = &self.doc.source()[span.clone()];
        let declaration = self.doc.syntax.declaration(span.start);
        if declaration.is_some_and(|fields| Field(fields.ty).ends(path)) {
            let name = value
                .as_str()
                .filter(|name| is_identifier(name))
                .ok_or_else(|| self.doc.conflict(path, "expected a type name"))?;
            self.replace(span, name.into());
        } else if declaration.is_some() || matches!(token, "?" | "=") {
            // A bare type also implies a required flag. Insert the marker
            // after it so an edit to the name can use the same revision.
            let required = value
                .as_bool()
                .ok_or_else(|| self.doc.conflict(path, "expected a boolean"))?;
            match (token, required) {
                ("=", true) => {
                    return Err(self
                        .doc
                        .conflict(path, "a default makes this field optional"));
                }
                ("?", true) => self.replace(span, String::new()),
                ("?" | "=", false) | (_, true) => {}
                (_, false) => self.replace(span.end..span.end, "?".into()),
            }
        } else {
            if token.starts_with('{')
                && let Some(key) = self.doc.syntax.group_key(span.start)
            {
                // A shared name token follows the same overlap rules as its value.
                let name = &self.doc.source()[key.clone()];
                self.replace(key, format!("{name}:"));
            }
            self.replace(span, data_text(value));
        }
        Ok(())
    }

    pub(crate) fn append(&mut self, text: &str) {
        let at = self.doc.syntax.body.end;
        let nl = self.doc.newline();
        let pad = if self.doc.source()[..at].ends_with('\n') {
            ""
        } else {
            nl
        };
        self.replace(at..at, format!("{pad}    {text}{nl}"));
    }

    /// Append a node declaration.
    ///
    /// Use [`Self::connect`] in the same edit when the new node must be
    /// reachable. The [`Document::parse`] example defines the `Map` used here.
    ///
    /// # Examples
    ///
    /// ```
    /// # use graaf_edit::Document;
    /// # #[derive(graaf::GraphSchema, serde::Deserialize, serde::Serialize)]
    /// # struct Map { #[graaf(nodes)] stops: Vec<Stop>, #[graaf(edges)] routes: Vec<Route> }
    /// # #[derive(graaf::Node, serde::Deserialize, serde::Serialize)]
    /// # struct Stop { #[graaf(id)] id: String, #[graaf(kind)] kind: Place }
    /// # #[derive(graaf::NodeKind, serde::Deserialize, serde::Serialize)]
    /// # enum Place { Park, Pier }
    /// # #[derive(graaf::Edge, serde::Deserialize, serde::Serialize)]
    /// # struct Route { #[graaf(from)] from: String, #[graaf(to)] to: String }
    /// let doc = Document::<Map>::parse("city.graaf", "Map { lake: Park }")?;
    /// let mut edit = doc.edit();
    /// edit.insert(&Stop { id: "dock".into(), kind: Place::Pier })?;
    /// edit.connect(&Route { from: "lake".into(), to: "dock".into() })?;
    /// let next = edit.apply()?;
    /// assert_eq!(next.checked().outgoing(0).len(), 1);
    /// # Ok::<(), graaf_edit::EditError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Return an error if the node cannot be printed with this schema.
    /// [`Self::apply`] checks for duplicate IDs.
    pub fn insert(&mut self, node: &G::Node) -> Result<(), EditError>
    where
        G::Node: Serialize,
    {
        let text = node_text::<G>(node).map_err(|e| e.in_document(&self.doc.file))?;
        self.append(&text);
        Ok(())
    }

    /// Remove a node declaration by ID.
    ///
    /// Remove or redirect its connections in the same edit. Leaving a
    /// reference to the node will make [`Self::apply`] fail.
    ///
    /// # Examples
    ///
    /// This uses the `Map` from [`Document::parse`].
    ///
    /// ```
    /// # use graaf_edit::Document;
    /// # #[derive(graaf::GraphSchema, serde::Deserialize, serde::Serialize)]
    /// # struct Map { #[graaf(nodes)] stops: Vec<Stop>, #[graaf(edges)] routes: Vec<Route> }
    /// # #[derive(graaf::Node, serde::Deserialize, serde::Serialize)]
    /// # struct Stop { #[graaf(id)] id: String, #[graaf(kind)] kind: Place }
    /// # #[derive(graaf::NodeKind, serde::Deserialize, serde::Serialize)]
    /// # enum Place { Park, Pier }
    /// # #[derive(graaf::Edge, serde::Deserialize, serde::Serialize)]
    /// # struct Route { #[graaf(from)] from: String, #[graaf(to)] to: String }
    /// let source = "Map { lake: Park dock: Pier lake -> dock }";
    /// let doc = Document::<Map>::parse("city.graaf", source)?;
    /// let edge = doc.edge(0)?;
    /// let mut edit = doc.edit();
    /// edit.disconnect(&edge)?;
    /// edit.remove("dock")?;
    /// let next = edit.apply()?;
    /// assert_eq!(next.checked().node_indices().len(), 1);
    /// assert!(next.edit().disconnect(&edge).is_err()); // The handle belongs to doc.
    /// # Ok::<(), graaf_edit::EditError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Return an error if the node ID is unknown.
    pub fn remove(&mut self, id: &str) -> Result<(), EditError> {
        let path = Segment::path(&[Field(G::SCHEMA.nodes), Index(self.node(id)?)]);
        self.erase(self.doc.span(&path)?);
        Ok(())
    }

    pub(crate) fn erase(&mut self, mut span: Range<usize>) {
        let tail = &self.doc.source()[span.end..];
        if tail.trim_start().starts_with(',') {
            span.end += tail.len() - tail.trim_start().len() + 1;
        }
        self.replace(span, String::new());
    }

    /// Apply the queued edits together and check the new revision.
    ///
    /// The original document stays unchanged. Obtain new edge handles with
    /// [`Document::edge`] before editing the result.
    ///
    /// # Errors
    ///
    /// Return an error for overlapping changes, malformed values, unresolved
    /// references or failed graph rules. No partial revision is returned.
    pub fn apply(mut self) -> Result<Document<G>, EditError>
    where
        G: DeserializeOwned,
    {
        self.resolve_edges()?;
        self.replacements
            .sort_by_key(|(span, _)| (span.start, span.end));
        self.replacements
            .dedup_by(|a, b| !a.0.is_empty() && *a == *b);
        let source = self.doc.source();
        let mut output = String::with_capacity(source.len());
        let mut offset = 0;
        for (span, value) in self.replacements {
            output.push_str(
                source
                    .get(offset..span.start)
                    .ok_or_else(|| self.doc.conflict("$", "overlapping edits"))?,
            );
            output.push_str(&value);
            offset = span.end;
        }
        output.push_str(&source[offset..]);
        Document::parse(&self.doc.file, output)
    }
}
