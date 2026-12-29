use crate::{Document, Edit, EditError};
use graaf_format::data_text;
use graaf_schema::Segment;
use graaf_schema::Segment::{Field, Index};
use graaf_schema::{Edge, GraphSchema, Node};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::ops::Range;

/// A checked candidate. A rewrite needs explicit review because formatting may change.
#[derive(Debug)]
pub enum Preview<G> {
    /// The requested data fits a checked edit that retains the original comments.
    Patch(Document<G>),
    /// A full format and reparse was needed. Review the text before saving it.
    Rewrite(Document<G>),
}

impl<G: GraphSchema> Preview<G> {
    /// Return `true` if applying this preview can replace layout and drop comments.
    #[must_use]
    pub const fn is_rewrite(&self) -> bool {
        matches!(self, Self::Rewrite(_))
    }
    /// Borrow the candidate text for display or comparison with the original.
    pub fn source(&self) -> &str {
        match self {
            Self::Patch(doc) | Self::Rewrite(doc) => doc.source(),
        }
    }
}

impl<G: GraphSchema + Serialize + DeserializeOwned> Document<G>
where
    G::Edge: Serialize,
    G::Node: Serialize,
{
    fn comments(&self) -> impl Iterator<Item = &str> {
        self.syntax
            .comments
            .iter()
            .map(|r| &self.source()[r.clone()])
    }

    /// Try to express a replacement graph as edits to this document.
    ///
    /// A [`Preview::Patch`] preserves the comments and reproduces the requested
    /// data. When that fails, inspect the [`Preview::Rewrite`] before saving.
    /// Both variants contain a checked revision. The original is unchanged.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf_edit::{Document, EditError, Preview};
    /// use graaf::GraphSchema;
    /// use serde::{Serialize, de::DeserializeOwned};
    ///
    /// fn patch<G>(doc: &Document<G>, target: &G) -> Result<Option<Document<G>>, EditError>
    /// where
    ///     G: GraphSchema + Serialize + DeserializeOwned,
    ///     G::Node: Serialize,
    ///     G::Edge: Serialize,
    /// {
    ///     match doc.preview(target)? {
    ///         Preview::Patch(next) => Ok(Some(next)),
    ///         Preview::Rewrite(_) => Ok(None), // Ask the author to review the rewrite.
    ///     }
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Return an error if serialization fails or the candidate cannot be
    /// read back as the requested graph.
    pub fn preview(&self, target: &G) -> Result<Preview<G>, EditError> {
        let before = self.data("$", self.checked().graph())?;
        let after = self.data("$", target)?;
        let mut edits = self.edit();
        if edits.reconcile(target, &before, &after).is_ok()
            && let Ok(next) = edits.apply()
            && self.comments().eq(next.comments())
            && self.data("$", next.checked().graph())? == after
        {
            return Ok(Preview::Patch(next));
        }
        let source = graaf_format::to_string(target).map_err(|e| e.in_document(&self.file))?;
        let next = Self::parse(&self.file, source)?;
        if self.data("$", next.checked().graph())? != after {
            return Err(self.conflict(
                "$",
                "the printed graph does not reproduce the requested data",
            ));
        }
        Ok(Preview::Rewrite(next))
    }
}

impl<G: GraphSchema> Edit<'_, G> {
    fn reconcile(&mut self, target: &G, before: &Value, after: &Value) -> Result<(), EditError>
    where
        G::Edge: Serialize,
        G::Node: Serialize,
    {
        if before == after {
            return Ok(());
        }
        let s = G::SCHEMA;
        let old = self.doc.checked().graph();
        for (i, (a, b)) in old.nodes().iter().zip(target.nodes()).enumerate() {
            let row = Segment::path(&[Field(s.nodes), Index(i)]);
            if a.id() != b.id() {
                self.rename_node(i, b.id())?;
            }
            if a.kind_name() != b.kind_name() {
                return Err(self.doc.conflict(row, "node kind changed"));
            }
            self.fields(
                &row,
                &before[s.nodes][i],
                &after[s.nodes][i],
                &[Some(s.id), s.requires],
            )?;
        }
        for node in target.nodes().iter().skip(old.nodes().len()) {
            self.insert(node)?;
        }
        for node in old.nodes().iter().skip(target.nodes().len()) {
            self.remove(node.id())?;
        }
        for (i, (a, b)) in old.edges().iter().zip(target.edges()).enumerate() {
            let row = Segment::path(&[Field(s.edges), Index(i)]);
            let left = &before[s.edges][i];
            let right = &after[s.edges][i];
            // Keep a shared token when both connections agree on its new ID.
            let from = a.source_id() != b.source_id();
            let to = a.target_id() != b.target_id();
            let split_left = from
                && i > 0
                && target.edges()[i - 1].target_id() != b.source_id()
                && self.doc.shares_target(i - 1)?;
            let split_right = to
                && target
                    .edges()
                    .get(i + 1)
                    .is_some_and(|next| next.source_id() != b.target_id())
                && self.doc.shares_target(i)?;
            // Edit a metadata value or a payload of the same kind in place.
            // A different named kind needs a new arrow.
            let new_arrow = s.port.is_some_and(|p| {
                left[p] != right[p]
                    && !same_variant(&left[p], &right[p])
                    && (right.get(p).is_none() || self.key_span(&row, p).is_none())
            });
            if split_left || split_right || new_arrow {
                self.replace_edge(&self.doc.edge(i)?, b)?;
                continue;
            }
            if from {
                self.replace(self.doc.endpoint(i, s.from)?, b.source_id().into());
            }
            if to {
                self.replace(self.doc.endpoint(i, s.to)?, b.target_id().into());
            }
            self.fields(&row, left, right, &[Some(s.from), Some(s.to)])?;
        }
        for edge in target.edges().iter().skip(old.edges().len()) {
            self.connect(edge)?;
        }
        for i in target.edges().len()..old.edges().len() {
            self.disconnect(&self.doc.edge(i)?)?;
        }
        self.fields("", before, after, &[Some(s.nodes), Some(s.edges), s.entry])
    }

    fn fields(
        &mut self,
        path: &str,
        before: &Value,
        after: &Value,
        skip: &[Option<&str>],
    ) -> Result<(), EditError> {
        if before == after {
            return Ok(());
        }
        match (before, after) {
            (Value::Object(a), Value::Object(b)) => {
                for (key, next) in b {
                    if skip.contains(&Some(key.as_str())) {
                        continue;
                    }
                    let mut child = path.to_owned();
                    Segment::Key(key).push(&mut child);
                    if let Some(prev) = a.get(key) {
                        self.fields(&child, prev, next, &[])?;
                    } else if a.len() == b.len() && !path.is_empty() {
                        // Only a single substitution with an unchanged value
                        // identifies which key token to replace.
                        let mut missing = a.iter().filter(|(k, _)| !b.contains_key(*k));
                        let Some((old, prev)) = missing.next() else {
                            return Err(self.doc.conflict(path, "missing original key"));
                        };
                        if prev != next || missing.next().is_some() {
                            return Err(self.doc.conflict(path, "ambiguous key change"));
                        }
                        let span = self
                            .key_span(path, old)
                            .ok_or_else(|| self.doc.conflict(path, "missing key token"))?;
                        let quoted = self.doc.source()[span.clone()].starts_with('"');
                        self.replace(span, key_text(key, quoted));
                    } else {
                        self.add_field(path, key, next)?;
                    }
                }
            }
            (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
                for (i, (prev, next)) in a.iter().zip(b).enumerate() {
                    if prev != next {
                        self.fields(&format!("{path}[{i}]"), prev, next, &[])?;
                    }
                }
            }
            _ => {
                self.set_value(path, after)?;
            }
        }
        Ok(())
    }

    fn key_span(&self, path: &str, key: &str) -> Option<Range<usize>> {
        let mut field = path.to_owned();
        Segment::Key(key).push(&mut field);
        self.doc.syntax.key_for(self.doc.fields.get(&field)?.start)
    }

    fn add_field(&mut self, path: &str, key: &str, value: &Value) -> Result<(), EditError> {
        let text = data_text(value);
        let key_text = key_text(key, false);
        if path.is_empty() {
            if G::SCHEMA.footer.contains(&key) {
                self.append(&format!("{key_text}: {text}"));
            } else {
                let at = self.doc.syntax.body.start;
                let nl = self.doc.newline();
                self.replace(at..at, format!("{nl}    {key_text}: {text}{nl}"));
            }
        } else {
            let span = self.doc.span(path)?;
            if !self.doc.source()[span.clone()].starts_with('{') {
                return Err(self.doc.conflict(path, "expected an existing record"));
            }
            let at = span.start + 1;
            let pad = if self.doc.source()[at..].starts_with(char::is_whitespace) {
                ""
            } else {
                " "
            };
            self.replace(at..at, format!(" {key_text}: {text}{pad}"));
        }
        Ok(())
    }
}

fn same_variant(left: &Value, right: &Value) -> bool {
    matches!((left, right), (Value::Object(a), Value::Object(b)) if a.len() == 1 && a.keys().eq(b.keys()))
}

fn key_text(key: &str, quoted: bool) -> String {
    if !quoted && graaf_schema::is_identifier(key) {
        key.to_owned()
    } else {
        Value::from(key).to_string()
    }
}
