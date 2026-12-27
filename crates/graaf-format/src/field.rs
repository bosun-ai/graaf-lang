use graaf_schema::{FieldSet, Segment};

pub(super) fn path_for(path: &serde_path_to_error::Path, fields: &FieldSet) -> String {
    use serde_path_to_error::Segment as Part;
    let mut result = String::new();
    for part in path {
        match part {
            Part::Seq { index } => Segment::Index(*index),
            Part::Map { key } if result.is_empty() => {
                Segment::Field(fields.resolve(key).map_or(key.as_str(), |map| map.output))
            }
            Part::Map { key } => Segment::Key(key),
            Part::Enum { variant } => Segment::Field(variant),
            Part::Unknown => Segment::Field("?"),
        }
        .push(&mut result);
    }
    result
}
