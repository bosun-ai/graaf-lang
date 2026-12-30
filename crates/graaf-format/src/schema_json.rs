//! Serde owns JSON decoding. To locate semantic errors, walk only the failing
//! path through borrowed JSON fragments, keeping the original UTF-8 offsets.
use super::Schema;
use crate::{Error, Segment, SourceMap};
use graaf_schema::{SchemaDefinition, Violation};
use serde_json::value::RawValue;
use std::{collections::BTreeMap, ops::Range, path::Path};

impl Schema {
    /// Read the Serde representation of a schema. This takes a Graaf definition
    /// with `kinds` and `relations`, not a JSON Schema validation document.
    ///
    /// ```
    /// # use graaf_format::Schema;
    /// let text = r#"{"name":"Map","kinds":[{"name":"Town","definition":"Unit"}],"relations":[]}"#;
    /// let schema = Schema::from_json_at("map.json", text)?;
    /// schema.parse("city.graaf", "Map { a: Town }")?;
    /// # Ok::<(), graaf_format::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Return the path of invalid JSON, a bad reference or an invalid declaration.
    pub fn from_json_at(path: impl AsRef<Path>, source: &str) -> Result<Self, Error> {
        let path = path.as_ref();
        let mut reader = serde_json::Deserializer::from_str(source);
        let mut track = serde_path_to_error::Track::new();
        let definition = SchemaDefinition::from_record(serde_path_to_error::Deserializer::new(
            &mut reader,
            &mut track,
        ))
        .map_err(|error| {
            let mut field = crate::field::path_for(&track.path(), &graaf_schema::FieldSet::Plain);
            let span = error_span(source, &error, &mut field);
            Error::caused_by(span, error).at(&field).in_document(path)
        })?;
        reader
            .end()
            .map_err(|e| Error::caused_by(position(source, &e), e).in_document(path))?;
        Self::try_from(definition).map_err(|why: Violation| {
            let mut spans = SourceMap::new();
            for key in [Some(why.path.as_str()), why.conflict()]
                .into_iter()
                .flatten()
            {
                if let Some(span) = locate(source, key) {
                    spans.insert(key.to_owned(), span);
                }
            }
            Error::rule(why, "relations", &spans, source.len()).in_document(path)
        })
    }
}

fn error_span(source: &str, error: &serde_json::Error, field: &mut String) -> Range<usize> {
    let point = position(source, error);
    if !error.is_data() {
        return point;
    }
    // Serde stops on the closing quote for an unknown or duplicate key.
    // Highlight that occurrence even if the same name occurs in another row.
    let message = error.to_string();
    if (message.starts_with("unknown field `") || message.starts_with("duplicate field `"))
        && let Some(prefix) = source[..point.end].strip_suffix('"')
        && let Some((start, _)) = prefix.rmatch_indices('"').find(|(i, _)| {
            prefix[..*i]
                .bytes()
                .rev()
                .take_while(|b| *b == b'\\')
                .count()
                .is_multiple_of(2)
        })
        && let Ok(key) = serde_json::from_str::<String>(&source[start..point.end])
    {
        if !Segment::Key(&key).ends(field) {
            Segment::Key(&key).push(field);
        }
        return start..point.end;
    }
    locate(source, field).unwrap_or(point)
}

fn position(source: &str, error: &serde_json::Error) -> Range<usize> {
    if error.is_eof() {
        return source.len()..source.len();
    }
    let line: usize = source
        .split_inclusive('\n')
        .take(error.line().saturating_sub(1))
        .map(str::len)
        .sum();
    let at =
        source.floor_char_boundary((line + error.column().saturating_sub(1)).min(source.len()));
    at..at + source[at..].chars().next().map_or(0, char::len_utf8)
}

fn locate(source: &str, mut path: &str) -> Option<Range<usize>> {
    let mut current = source;
    while !path.is_empty() {
        (current, path) = if current.trim_start().starts_with('[') {
            let (index, tail) = path.strip_prefix('[')?.split_once(']')?;
            let items: Vec<&RawValue> = serde_json::from_str(current).ok()?;
            (items.get(index.parse::<usize>().ok()?)?.get(), tail)
        } else {
            // Match the encoded key as a whole. A dotted field or a literal
            // bracket in a field name is data, never another path component.
            let fields: BTreeMap<String, &RawValue> = serde_json::from_str(current).ok()?;
            fields.into_iter().find_map(|(name, value)| {
                let key = Segment::path(&[Segment::Key(&name)]);
                let tail = path.strip_prefix(&key)?;
                (tail.is_empty() || tail.starts_with(['.', '['])).then_some((value.get(), tail))
            })?
        };
        path = path.strip_prefix('.').unwrap_or(path);
    }
    let start = current.as_ptr() as usize - source.as_ptr() as usize;
    Some(start..start + current.len())
}
