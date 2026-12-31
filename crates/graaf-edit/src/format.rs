use crate::{Document, EditError};
use graaf_schema::{GraphSchema, Segment};
use serde::{Serialize, de::DeserializeOwned};

impl<G: GraphSchema + Serialize + DeserializeOwned> Document<G>
where
    G::Node: Serialize,
    G::Edge: Serialize,
{
    /// Format this source and check the new revision before returning it.
    ///
    /// Keep comments, declaration order and chain boundaries. The result
    /// has its own locations and edit handles. The original is unchanged.
    ///
    /// ```
    /// use graaf::GraphSchema;
    /// use graaf_edit::{Document, EditError};
    /// use serde::{Serialize, de::DeserializeOwned};
    ///
    /// fn needs_formatting<G: GraphSchema + Serialize + DeserializeOwned>(
    ///     doc: &Document<G>,
    /// ) -> Result<bool, EditError>
    /// where
    ///     G::Node: Serialize,
    ///     G::Edge: Serialize,
    /// {
    ///     Ok(doc.format()?.source() != doc.source())
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Return an error if the new revision fails a graph check or differs
    /// in its serialized data or comments.
    pub fn format(&self) -> Result<Self, EditError> {
        let text = self.formatted_text();
        let next = Self::parse(&self.file, text)?;
        if !self.comments().eq(next.comments()) {
            return Err(self.conflict("$", "formatting would change the comments"));
        }
        let before = self.checked().graph();
        let after = next.checked().graph();
        let fields =
            |graph: &G| graaf_format::graph_fields(graph).map_err(|e| e.in_document(&self.file));
        let original = fields(before)?;
        let formatted = fields(after)?;
        if let Some(key) = original
            .keys()
            .chain(formatted.keys())
            .find(|key| original.get(*key) != formatted.get(*key))
        {
            return Err(self.conflict(
                Segment::path(&[Segment::Field(key)]),
                "formatting would change the graph",
            ));
        }
        self.check_rows(G::SCHEMA.nodes, before.nodes(), after.nodes())?;
        self.check_rows(G::SCHEMA.edges, before.edges(), after.edges())?;
        Ok(next)
    }

    fn check_rows<T: Serialize>(
        &self,
        field: &str,
        before: &[T],
        after: &[T],
    ) -> Result<(), EditError> {
        if before.len() != after.len() {
            return Err(self.conflict(field, "formatting would change the row count"));
        }
        for (index, (left, right)) in before.iter().zip(after).enumerate() {
            let path = || Segment::path(&[Segment::Field(field), Segment::Index(index)]);
            let encode = |row: &T| {
                serde_json::to_value(row).map_err(|source| EditError::Data {
                    document: self.file.clone(),
                    path: path(),
                    source,
                })
            };
            if encode(left)? != encode(right)? {
                return Err(self.conflict(path(), "formatting would change the graph"));
            }
        }
        Ok(())
    }
}

impl<G: GraphSchema> Document<G> {
    fn formatted_text(&self) -> String {
        let newline = self.newline();
        let first = |field| {
            self.fields
                .get(&Segment::path(&[Segment::Field(field), Segment::Index(0)]))
                .map(|s| s.start)
        };
        let sections = [first(G::SCHEMA.nodes), first(G::SCHEMA.edges)];
        let mut rows = self.syntax.statements.iter().copied().peekable();
        let mut text = String::with_capacity(self.source().len());
        if self.source().starts_with('\u{feff}') {
            text.push('\u{feff}');
        }
        let mut previous = "";
        let mut end = text.len();
        let mut depth = 0;
        let mut tokens = self.tokens(end);
        while let Some(token) = tokens.next() {
            let word = token.text;
            let row = rows.next_if_eq(&token.start).is_some();
            let closing = matches!(word, "}" | "]");
            if closing {
                depth -= 1;
            }
            let after_comment = previous.starts_with("//");
            let comment = word.starts_with("//");
            let break_here = row
                || token.start == self.syntax.body.end
                || after_comment
                || (depth > 1 || closing || comment)
                    && self.source()[end..token.start].contains('\n');

            if !previous.is_empty() {
                if break_here {
                    if !after_comment && previous != "{" && sections.contains(&Some(token.start)) {
                        text.push_str(newline);
                    }
                    // A CR before the LF already belongs to the comment span.
                    text.push_str(if after_comment { "\n" } else { newline });
                    let continued = after_comment && !row && depth == 1 && !closing && !comment;
                    indent(&mut text, depth + usize::from(continued));
                } else if comment || !token.attached && spaced(previous, word) {
                    text.push(' ');
                }
            }
            // Look past comments without consuming them. A quoted key stays
            // on one line even when it contains a whole sentence.
            let key = word.starts_with('"')
                && tokens
                    .clone()
                    .find(|t| !t.text.starts_with("//"))
                    .is_some_and(|t| t.text == ":");
            if key || !paragraph(&mut text, word, depth, newline) {
                text.push_str(word);
            }
            if matches!(word, "{" | "[") {
                depth += 1;
            }
            previous = word;
            end = token.start + word.len();
        }
        text.push_str(if previous.starts_with("//") {
            "\n"
        } else {
            newline
        });
        text
    }

    // Only split layout punctuation. The reader already located every string,
    // comment and arrow, including those embedded in a named arrow's payload.
    fn tokens(&self, mut at: usize) -> impl Iterator<Item = Token<'_>> + Clone {
        let source = self.source();
        let mut arrows = self.syntax.arrows.iter().peekable();
        let mut strings = self.syntax.strings.iter().peekable();
        let mut comments = self.syntax.comments.iter().peekable();
        std::iter::from_fn(move || {
            let rest = source[at..].trim_start();
            if rest.is_empty() {
                return None;
            }
            let start = source.len() - rest.len();
            let mut attached = false;
            at = if let Some(span) = strings
                .next_if(|s| s.start == start)
                .or_else(|| comments.next_if(|s| s.start == start))
            {
                span.end
            } else if let Some(arrow) = arrows.next_if(|s| s.end - 2 == start) {
                attached = source[arrow.clone()].starts_with('-') && arrow.start < start;
                arrow.end
            } else {
                let limit = arrows.peek().map_or(source.len(), |a| {
                    if start < a.start { a.start } else { a.end - 2 }
                });
                let part = &source[start..limit];
                let length = part
                    .find(|c: char| c.is_whitespace() || "{}[](),:=?\"/".contains(c))
                    .unwrap_or(part.len());
                start + length.max(1)
            };
            Some(Token {
                start,
                text: &source[start..at],
                attached,
            })
        })
    }
}

struct Token<'a> {
    start: usize,
    text: &'a str,
    // Join the end of a named arrow to its kind or payload.
    attached: bool,
}

fn spaced(left: &str, right: &str) -> bool {
    !(matches!(left, "(" | "[" | "-")
        || left.ends_with('.')
        || matches!(right, "," | ":" | "?" | "(" | ")" | "]")
        || right.starts_with('.')
        || left == "{" && right == "}")
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("    ");
    }
}

fn paragraph(out: &mut String, word: &str, depth: usize, newline: &str) -> bool {
    // Preserve block strings verbatim. Only the writer decides where an
    // ordinary quoted string can safely fold, including template expressions.
    if word.len() > 40
        && word.starts_with('"')
        && !word.starts_with("\"\"\"")
        && let Ok(value) = serde_json::from_str::<String>(word)
        && let printed = graaf_format::data_text(&value.into())
        && let Some((first, rest)) = printed.split_once('\n')
    {
        out.push_str(first);
        for line in rest.split('\n') {
            out.push_str(newline);
            if !line.is_empty() {
                indent(out, depth.saturating_sub(1));
                out.push_str(line);
            }
        }
        true
    } else {
        false
    }
}
