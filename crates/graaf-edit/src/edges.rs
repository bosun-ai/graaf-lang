use crate::{Edit, EditError, Occurrence};
use graaf_format::edge_text;
use graaf_schema::{Edge, GraphSchema, Node};
use serde::Serialize;

pub(crate) enum Change {
    Remove,
    Arrow(String),
    Replace {
        from: String,
        to: String,
        text: String,
    },
}

impl<G: GraphSchema> Edit<'_, G> {
    /// Append a connection, preserving parallel edges.
    ///
    /// # Errors
    /// The edge must have a printable representation.
    pub fn connect(&mut self, edge: &G::Edge) -> Result<(), EditError>
    where
        G::Edge: Serialize,
    {
        let text = edge_text::<G>(edge).map_err(|e| e.in_document(&self.doc.file))?;
        self.append(&text);
        Ok(())
    }

    fn change(&mut self, id: &Occurrence, change: Change) -> Result<(), EditError> {
        let index = self.doc.verify(id)?;
        if self.edges.contains_key(&index) {
            return Err(self.doc.conflict(
                format!("{}[{index}]", G::SCHEMA.edges),
                "connection already edited",
            ));
        }
        self.edges.insert(index, change);
        Ok(())
    }

    /// Remove exactly one connection, splitting a chain if needed.
    ///
    /// # Errors
    /// Fails for a stale selection or a second change to the same edge.
    pub fn disconnect(&mut self, id: &Occurrence) -> Result<(), EditError> {
        self.change(id, Change::Remove)
    }

    /// Change endpoints, relationship kind or metadata on one occurrence.
    ///
    /// # Errors
    /// Fails for stale, conflicting or unprintable changes.
    pub fn replace_edge(&mut self, id: &Occurrence, edge: &G::Edge) -> Result<(), EditError>
    where
        G::Edge: Serialize,
    {
        let text = edge_text::<G>(edge).map_err(|e| e.in_document(&self.doc.file))?;
        let i = self.doc.verify(id)?;
        let old = &self.doc.checked().graph().edges()[i];
        let row = format!("{}[{i}]", G::SCHEMA.edges);
        if old.source_id() == edge.source_id()
            && old.target_id() == edge.target_id()
            && self.doc.span(&row)?.end == self.doc.span(&format!("{row}.{}", G::SCHEMA.to))?.end
            && let Some(part) = text
                .strip_prefix(edge.source_id())
                .and_then(|tail| tail.strip_suffix(&format!(" {}", edge.target_id())))
        {
            return self.change(id, Change::Arrow(part.trim().to_owned()));
        }
        self.change(
            id,
            Change::Replace {
                from: edge.source_id().into(),
                to: edge.target_id().into(),
                text,
            },
        )
    }

    /// Split one connection with a new declaration and two explicitly typed edges.
    ///
    /// # Errors
    /// Both edges must connect the old endpoints through the new node.
    pub fn insert_between(
        &mut self,
        id: &Occurrence,
        node: &G::Node,
        left: &G::Edge,
        right: &G::Edge,
    ) -> Result<(), EditError>
    where
        G::Node: Serialize,
        G::Edge: Serialize,
    {
        let index = self.doc.verify(id)?;
        let original = &self.doc.checked().graph().edges()[index];
        if left.source_id() != original.source_id()
            || right.target_id() != original.target_id()
            || left.target_id() != node.id()
            || right.source_id() != node.id()
        {
            return Err(self.doc.conflict(
                format!("{}[{index}]", G::SCHEMA.edges),
                "new edges must pass through the inserted node",
            ));
        }
        let print = |e: &G::Edge| edge_text::<G>(e).map_err(|e| e.in_document(&self.doc.file));
        let mut text = print(left)?;
        let tail = print(right)?;
        let suffix = tail.strip_prefix(node.id()).ok_or_else(|| {
            self.doc
                .conflict(G::SCHEMA.id, "inconsistent serialized ID")
        })?;
        text.push_str(suffix);
        let declaration =
            graaf_format::node_text::<G>(node).map_err(|e| e.in_document(&self.doc.file))?;
        self.change(
            id,
            Change::Replace {
                from: left.source_id().into(),
                to: right.target_id().into(),
                text,
            },
        )?;
        self.append(&declaration);
        Ok(())
    }

    // A chain shares a target token with the next source. Keep a shared token
    // with its left edge and split at it only when the endpoint changes.
    pub(crate) fn resolve_edges(&mut self) -> Result<(), EditError> {
        let doc = self.doc;
        let s = G::SCHEMA;
        let count = doc.checked().graph().edges().len();
        let row = |i: usize| format!("{}[{i}]", s.edges);
        let shared = |i: usize| -> Result<bool, EditError> {
            Ok(i + 1 < count
                && doc.span(&format!("{}.{}", row(i), s.to))?
                    == doc.span(&format!("{}.{}", row(i + 1), s.from))?)
        };
        let mut changes = std::mem::take(&mut self.edges);
        let split = format!("{}    ", doc.newline());
        let mut previous: Option<(usize, Option<String>)> = None;
        while let Some((i, change)) = changes.pop_first() {
            let mut end = i;
            let mut span = doc.span(&row(i))?;
            let old = &doc.checked().graph().edges()[i];
            let left = i > 0 && shared(i - 1)?;
            if left {
                span.start = doc.span(&row(i - 1))?.end;
            }
            let upstream = match &previous {
                Some((j, target)) if *j + 1 == i => target.as_deref(),
                _ => Some(old.source_id()),
            };
            let mut text = match change {
                Change::Arrow(mut arrow) => {
                    let token = doc.syntax.arrows[i].clone();
                    if !arrow.starts_with("->")
                        && !doc.source()[..token.start].ends_with(char::is_whitespace)
                    {
                        arrow.insert(0, ' ');
                    }
                    self.replace(token, arrow);
                    continue;
                }
                Change::Remove => {
                    while shared(end)? && matches!(changes.get(&(end + 1)), Some(Change::Remove)) {
                        end += 1;
                        changes.remove(&end);
                        span.end = doc.span(&row(end))?.end;
                    }
                    previous = Some((end, None));
                    if shared(end)?
                        && !matches!(changes.get(&(end + 1)), Some(Change::Replace { .. }))
                    {
                        let tail = doc.checked().graph().edges()[end].target_id();
                        if left {
                            format!("{split}{tail}")
                        } else {
                            tail.to_owned()
                        }
                    } else if !left && !shared(end)? {
                        self.erase(span);
                        continue;
                    } else {
                        String::new()
                    }
                }
                Change::Replace { from, to, text } => {
                    let mut replacement = if !left {
                        text
                    } else if Some(from.as_str()) == upstream {
                        let suffix = text.strip_prefix(&from).ok_or_else(|| {
                            doc.conflict(row(i), "inconsistent serialized source")
                        })?;
                        let before = &doc.source()[span.start..doc.syntax.arrows[i].start];
                        format!("{before}{}", suffix.trim_start())
                    } else {
                        format!("{split}{text}")
                    };
                    if shared(i)?
                        && to != old.target_id()
                        && !matches!(
                            changes.get(&(i + 1)),
                            Some(Change::Replace { .. } | Change::Remove)
                        )
                    {
                        replacement.push_str(&split);
                        replacement.push_str(old.target_id());
                    }
                    previous = Some((i, Some(to)));
                    replacement
                }
            };
            // A compact arrow can become a named arrow, which needs a separator.
            if left && text.starts_with('-') && !text.starts_with("->") {
                text.insert(0, ' ');
            }
            self.replace(span, text);
        }
        Ok(())
    }
}
