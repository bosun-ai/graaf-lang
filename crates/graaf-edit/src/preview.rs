use crate::{Document, Edit, EditError};
use graaf_format::{Segment, data_text};
use graaf_schema::{Edge, GraphSchema, Node};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

/// A checked candidate. A rewrite needs explicit review because formatting may change.
#[derive(Debug)]
pub enum Preview<G> {
    Patch(Document<G>),
    Rewrite(Document<G>),
}

impl<G: GraphSchema> Preview<G> {
    #[must_use]
    pub const fn is_rewrite(&self) -> bool {
        matches!(self, Self::Rewrite(_))
    }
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
    /// Reconcile an external typed graph with this source. Accept a patch only
    /// after comparing every serialized field of the checked result.
    ///
    /// # Errors
    /// Returns an error when the requested graph cannot be printed and checked.
    pub fn preview(&self, target: &G) -> Result<Preview<G>, EditError> {
        let before = self.data("$", self.checked().graph())?;
        let after = self.data("$", target)?;
        let mut edits = self.edit();
        if edits.reconcile(target, &before, &after).is_ok()
            && let Ok(next) = edits.apply()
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
            let row = format!("{}[{i}]", s.nodes);
            if a.id() != b.id() {
                self.rename(a.id(), b.id())?;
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
            let row = format!("{}[{i}]", s.edges);
            let left = &before[s.edges][i];
            let right = &after[s.edges][i];
            if a.source_id() != b.source_id() || a.target_id() != b.target_id() {
                // A rename already edits the shared endpoints. The final
                // read-back detects any additional rebinding in this case.
                if (a.source_id() == b.source_id()
                    || target.nodes().iter().any(|n| n.id() == a.source_id()))
                    && (a.target_id() == b.target_id()
                        || target.nodes().iter().any(|n| n.id() == a.target_id()))
                {
                    self.replace_edge(&self.doc.edge(i)?, b)?;
                    continue;
                }
            }
            if s.port.is_some_and(|p| left[p] != right[p]) {
                self.replace_edge(&self.doc.edge(i)?, b)?;
            } else {
                self.fields(&row, left, right, &[Some(s.from), Some(s.to)])?;
            }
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
                let span = self.doc.span(path)?;
                if (before.is_array() || before.is_object())
                    && self.doc.source()[span.clone()].contains("//")
                {
                    return Err(self
                        .doc
                        .conflict(path, "this replacement could discard comments"));
                }
                self.replace(span, data_text(after));
            }
        }
        Ok(())
    }

    fn add_field(&mut self, path: &str, key: &str, value: &Value) -> Result<(), EditError> {
        let text = data_text(value);
        let key_text = if graaf_schema::is_identifier(key) {
            key.to_owned()
        } else {
            Value::from(key).to_string()
        };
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
            self.replace(at..at, format!(" {key_text}: {text} "));
        }
        Ok(())
    }
}
