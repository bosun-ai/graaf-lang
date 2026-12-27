use std::fmt::Write;

/// One part of a field location. Map keys are always literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment<'a> {
    Field(&'a str),
    Key(&'a str),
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
                    let _ = write!(path, "[{}]", serde_json::Value::from(key));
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
    #[must_use]
    pub fn path(parts: &[Self]) -> String {
        let mut path = String::new();
        for part in parts {
            part.push(&mut path);
        }
        path
    }
}

pub(super) fn path_for(path: &serde_path_to_error::Path) -> String {
    use serde_path_to_error::Segment as Part;
    let mut result = String::new();
    for part in path {
        match part {
            Part::Seq { index } => Segment::Index(*index),
            Part::Map { key } => Segment::Key(key),
            Part::Enum { variant } => Segment::Field(variant),
            Part::Unknown => Segment::Field("?"),
        }
        .push(&mut result);
    }
    result
}
