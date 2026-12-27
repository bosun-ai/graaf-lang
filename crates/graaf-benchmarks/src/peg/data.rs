use super::{Error, Rule, Token, span};
use crate::de::Object;
use graaf_schema::Declaration;
use serde_json::Value;

fn put(
    map: &mut Object,
    key: &Token<'_>,
    value: Value,
    declaration: Option<&Declaration>,
) -> Result<(), Error> {
    let name = match key.as_rule() {
        Rule::quoted => {
            serde_json::from_str(key.as_str()).map_err(|e| Error::caused_by(span(key), e))?
        }
        Rule::block => block(key.as_str()),
        _ => key.as_str().to_owned(),
    };
    if declaration.is_some_and(|fields| fields.is_reserved(&name)) {
        return Err(Error::new(span(key), "field belongs in the declaration")
            .at(&graaf::Segment::path(&[graaf::Segment::Key(&name)])));
    }
    insert(map, key, name, value)
}

pub(super) fn insert(
    map: &mut Object,
    key: &Token<'_>,
    name: String,
    value: Value,
) -> Result<(), Error> {
    if map.insert(name, value).is_some() {
        return Err(Error::new(span(key), "duplicate field").at(key.as_str()));
    }
    Ok(())
}

pub(super) fn record(token: Token<'_>, depth: usize) -> Result<Object, Error> {
    read_record(token, depth, None)
}

fn read_record(
    token: Token<'_>,
    depth: usize,
    declaration: Option<&Declaration>,
) -> Result<Object, Error> {
    let mut fields = Object::new();
    let mut members = token.into_inner();
    while let Some(key) = members.next() {
        let field =
            value(members.next().expect("value"), depth + 1).map_err(|e| e.under(key.as_str()))?;
        put(&mut fields, &key, field, declaration)?;
    }
    Ok(fields)
}

pub(super) fn value(token: Token<'_>, depth: usize) -> Result<Value, Error> {
    if depth > 64 {
        return Err(Error::new(span(&token), "data nested more than 64 levels"));
    }
    match token.as_rule() {
        Rule::record => record(token, depth).map(Value::Object),
        Rule::list => token
            .into_inner()
            .enumerate()
            .map(|(i, item)| value(item, depth + 1).map_err(|e| e.under(&format!("[{i}]"))))
            .collect::<Result<_, _>>()
            .map(Value::Array),
        Rule::block => Ok(Value::String(block(token.as_str()))),
        _ => serde_json::from_str(token.as_str()).map_err(|e| Error::caused_by(span(&token), e)),
    }
}

// The closing delimiter fixes the indentation removed from every complete line.
fn block(quoted: &str) -> String {
    let raw = &quoted[3..quoted.len() - 3];
    let Some(body) = raw.strip_prefix("\r\n").or_else(|| raw.strip_prefix('\n')) else {
        return raw.to_owned();
    };
    let Some((lines, indent)) = body.rsplit_once('\n').filter(|(_, s)| s.trim().is_empty()) else {
        return body.to_owned();
    };
    let mut out = String::with_capacity(lines.len());
    for (index, line) in lines.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let line = line.strip_suffix('\r').unwrap_or(line);
        out.push_str(line.strip_prefix(indent).unwrap_or(line));
    }
    out
}

pub(super) fn declarations(group: Token<'_>, roles: &Declaration) -> Result<Value, Error> {
    let mut fields = Object::new();
    for declaration in group.into_inner() {
        let mut parts = declaration.into_inner().peekable();
        let key = parts.next().expect("name");
        let ty = parts.next().expect("type").as_str();
        let optional = parts.next_if(|p| p.as_rule() == Rule::optional).is_some();
        let default = parts.next_if(|p| p.as_rule() == Rule::default_value);
        let mut data = parts
            .next()
            .map(|p| read_record(p, 0, Some(roles)))
            .transpose()
            .map_err(|e| e.under(key.as_str()))?
            .unwrap_or_default();
        data.insert(roles.ty.into(), ty.into());
        data.insert(
            roles.required.into(),
            (!optional && default.is_none()).into(),
        );
        if let Some(pair) = default {
            let item = value(pair.into_inner().next().expect("default"), 0).map_err(|e| {
                e.under(&graaf::Segment::path(&[graaf::Segment::Key(roles.default)]))
                    .under(key.as_str())
            })?;
            data.insert(roles.default.into(), item);
        }
        put(&mut fields, &key, data.into(), None)?;
    }
    Ok(fields.into())
}
