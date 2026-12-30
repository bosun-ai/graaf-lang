//! Review changes in the graph of declarations. Replay instances one at a time.
use crate::{Change, Edit, Error, compare::compare_items, rename::Names};
use graaf_format::Schema;
use graaf_schema::{Segment, Tag};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Declaration changes and the results for the supplied documents only.
#[must_use]
#[derive(Debug)]
pub struct SchemaComparison {
    /// Changed declarations and fields. Order and formatting alone are ignored.
    pub changes: Vec<SchemaChange>,
    /// Both reads of each supplied document, in input order.
    pub documents: Vec<DocumentCheck>,
}

/// The result of checking one unchanged source against both schemas.
#[derive(Debug)]
pub struct DocumentCheck {
    /// The caller's document path, even if both reads succeeded.
    pub document: PathBuf,
    /// The earlier schema's result, including the first error if it failed.
    pub before: Result<(), graaf_format::Error>,
    /// The later schema's result, including the first error if it failed.
    pub after: Result<(), graaf_format::Error>,
}

/// A declaration or field in one revision of a schema.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SchemaValue {
    /// Field path in this revision's source map.
    pub path: String,
    /// The value in the Serde representation of the schema.
    pub value: Value,
}

/// One change to a kind, relationship or graph field.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum SchemaChange {
    /// A declaration or field appears only in the later schema.
    Added {
        /// Kind, arrow or graph field being compared.
        subject: String,
        /// New value and its location.
        after: SchemaValue,
    },
    /// A declaration or field appears only in the earlier schema.
    Removed {
        /// Kind, arrow or graph field being compared.
        subject: String,
        /// Previous value and its location.
        before: SchemaValue,
    },
    /// The same declaration has different data in each revision.
    Updated {
        /// Kind, arrow or graph field being compared.
        subject: String,
        /// Previous value and its location.
        before: SchemaValue,
        /// New value and its location.
        after: SchemaValue,
    },
}

/// Compare two compiled project schemas and try each document under both.
///
/// A failure in a document is part of the report. An old success and a new
/// failure identify a regression in the supplied examples. An empty set of
/// examples says nothing about which instances either schema accepts.
///
/// Use [`Schema::from_str_with_spans`] for source ranges. A field may move,
/// so look up each path in its own revision's map.
///
/// ```
/// use graaf_diff::compare_schemas;
/// use graaf_format::Schema;
/// let text = r#"Schema { name: "Library" Book: Record { pages: "u32" } }"#;
/// let before = Schema::from_str_at("old.graaf", text)?;
/// let after = Schema::from_str_at("new.graaf", &text.replace("u32", "u8"))?;
/// let files = [("book.graaf", "Library { b: Book { pages: 420 } }")];
/// let report = compare_schemas(&before, &after, files)?;
/// assert_eq!(report.changes.len(), 1);
/// let book = &report.documents[0];
/// assert!(book.before.is_ok());
/// assert_eq!(book.after.as_ref().unwrap_err().path(), "nodes[0].kind.Book.pages");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Return a [`crate::Error`] if a declaration cannot be compared. Its path
/// identifies the revision and the affected field.
pub fn compare_schemas(
    before: &Schema,
    after: &Schema,
    documents: impl IntoIterator<Item = (impl AsRef<Path>, impl AsRef<str>)>,
) -> Result<SchemaComparison, Error> {
    let (a, b) = (before.definition(), after.definition());
    let mut rows = Vec::new();
    // Compilation already checked the declarations. Use the same identity
    // matching as compare(), without building two unused adjacency indexes.
    let names = Names::default();
    compare_items(a, b, &names, &names, &mut rows)?;
    let mut changes = Vec::new();
    for row in rows {
        match row {
            Change::Field {
                field,
                before,
                after,
            } => {
                let value = |value| SchemaValue {
                    path: field.clone(),
                    value,
                };
                fields(&mut changes, &field, before.map(value), after.map(value));
            }
            Change::Node { id, edit } => declaration(&mut changes, id, "kinds", edit),
            Change::Edge { from, to, edit, .. } => {
                let name = edit.item(&a.relations, &b.relations).name();
                declaration(
                    &mut changes,
                    format!("{from} -{name}-> {to}"),
                    "relations",
                    edit,
                );
            }
            Change::Reorder { .. } | Change::Rename { .. } => {}
        }
    }
    let documents = documents
        .into_iter()
        .map(|(document, source)| {
            let document = document.as_ref();
            let check = |schema: &Schema| schema.parse(document, source.as_ref()).map(drop);
            DocumentCheck {
                document: document.to_owned(),
                before: check(before),
                after: check(after),
            }
        })
        .collect();
    Ok(SchemaComparison { changes, documents })
}

fn declaration(changes: &mut Vec<SchemaChange>, subject: String, collection: &str, edit: Edit) {
    let row = |index, value| SchemaValue {
        path: format!("{collection}[{index}]"),
        value,
    };
    match edit {
        Edit::Added { index, value } => changes.push(SchemaChange::Added {
            subject,
            after: row(index, value),
        }),
        Edit::Removed { index, value } => changes.push(SchemaChange::Removed {
            subject,
            before: row(index, value),
        }),
        Edit::Updated {
            before_index,
            after_index,
            before,
            after,
        } => {
            fields(
                changes,
                &subject,
                Some(row(before_index, before)),
                Some(row(after_index, after)),
            );
        }
    }
}

fn fields(
    changes: &mut Vec<SchemaChange>,
    subject: &str,
    before: Option<SchemaValue>,
    after: Option<SchemaValue>,
) {
    if before.as_ref().map(|v| &v.value) == after.as_ref().map(|v| &v.value) {
        return;
    }
    let object = |side: &Option<SchemaValue>| side.as_ref().is_none_or(|s| s.value.is_object());
    if object(&before) && object(&after) {
        let members = |side: Option<SchemaValue>| match side {
            Some(SchemaValue {
                path,
                value: Value::Object(map),
            }) => (path, map),
            _ => Default::default(),
        };
        let (old, left) = members(before);
        let (new, mut right) = members(after);
        let member = |parent: &str, key: &str, value| {
            let mut path = parent.to_owned();
            Segment::Key(key).push(&mut path);
            SchemaValue { path, value }
        };
        for (key, value) in left {
            let next = right.remove(&key).map(|v| member(&new, &key, v));
            let previous = member(&old, &key, value);
            // A new variant replaces the whole kind, including an empty Record.
            match next {
                Some(after)
                    if key == "definition"
                        && matches!(
                            (&previous.value, &after.value),
                            (Value::Object(a), Value::Object(b)) if a.keys().ne(b.keys())
                        ) =>
                {
                    changes.push(SchemaChange::Updated {
                        subject: subject.to_owned(),
                        before: previous,
                        after,
                    });
                }
                next => fields(changes, subject, Some(previous), next),
            }
        }
        for (key, value) in right {
            fields(changes, subject, None, Some(member(&new, &key, value)));
        }
        return;
    }
    let subject = subject.to_owned();
    changes.push(match (before, after) {
        (None, Some(after)) => SchemaChange::Added { subject, after },
        (Some(before), None) => SchemaChange::Removed { subject, before },
        (Some(before), Some(after)) => SchemaChange::Updated {
            subject,
            before,
            after,
        },
        (None, None) => return,
    });
}
