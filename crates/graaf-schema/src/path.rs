use std::fmt::Write;

/// One part of a field location. Map keys are always literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment<'a> {
    /// The serialized name of a record field.
    Field(&'a str),
    /// One map key, even if it contains dots or brackets.
    Key(&'a str),
    /// A zero-based position in a list.
    Index(usize),
}

impl Segment<'_> {
    /// Append to a diagnostic path, quoting keys that contain path syntax.
    pub fn push(self, path: &mut String) {
        match self {
            Self::Index(i) => {
                let _ = write!(path, "[{i}]");
            }
            Self::Field(key) | Self::Key(key) => {
                if key.is_empty() || key.contains(['.', '[', ']', '"', '\\']) || key == "$" {
                    quoted_key(path, key);
                } else {
                    if !path.is_empty() {
                        path.push('.');
                    }
                    path.push_str(key);
                }
            }
        }
    }

    /// Whether this segment is the last component of an encoded source path.
    #[must_use]
    pub fn ends(self, path: &str) -> bool {
        let suffix = Self::path(&[self]);
        path.strip_suffix(&suffix).is_some_and(|parent| {
            parent.is_empty() || parent.ends_with('.') || suffix.starts_with('[')
        })
    }

    /// The unambiguous key used by the source map.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf::Segment::{self, Field, Index, Key};
    ///
    /// let mut path = Segment::path(&[Field("stops"), Index(2), Field("labels")]);
    /// Key("en.uk").push(&mut path);
    /// assert_eq!(path, r#"stops[2].labels["en.uk"]"#);
    /// assert!(Key("en.uk").ends(&path));
    /// ```
    #[must_use]
    pub fn path(parts: &[Self]) -> String {
        let mut path = String::new();
        for part in parts {
            part.push(&mut path);
        }
        path
    }
}

// Keep diagnostic paths independent of the text codec. Quote only keys that
// collide with path syntax, using the same escapes as a JSON string.
fn quoted_key(path: &mut String, key: &str) {
    path.push_str("[\"");
    for ch in key.chars() {
        match ch {
            '"' | '\\' => {
                path.push('\\');
                path.push(ch);
            }
            '\n' => path.push_str("\\n"),
            '\r' => path.push_str("\\r"),
            '\t' => path.push_str("\\t"),
            '\u{08}' => path.push_str("\\b"),
            '\u{0c}' => path.push_str("\\f"),
            '\0'..='\u{1f}' => {
                let _ = write!(path, "\\u{:04x}", u32::from(ch));
            }
            _ => path.push(ch),
        }
    }
    path.push_str("\"]");
}
