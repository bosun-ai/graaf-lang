use super::{Error, Rule, Token, span};
use crate::de::Object;
use serde_json::Value;

pub(super) fn insert(map: &mut Object, key: &Token<'_>, value: Value) -> Result<(), Error> {
    let name = match key.as_rule() {
        Rule::quoted => {
            serde_json::from_str(key.as_str()).map_err(|e| Error::caused_by(span(key), e))?
        }
        Rule::block => block(key.as_str()),
        _ => key.as_str().to_owned(),
    };
    if map.insert(name, value).is_some() {
        return Err(Error::new(span(key), "duplicate field").at(key.as_str()));
    }
    Ok(())
}

pub(super) fn record(token: Token<'_>, depth: usize) -> Result<Object, Error> {
    let mut fields = Object::new();
    let mut members = token.into_inner();
    while let Some(key) = members.next() {
        let field =
            value(members.next().expect("value"), depth + 1).map_err(|e| e.under(key.as_str()))?;
        insert(&mut fields, &key, field)?;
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

pub(super) fn parameters(group: Token<'_>) -> Result<Value, Error> {
    let mut fields = Object::new();
    for parameter in group.into_inner() {
        let mut parts = parameter.into_inner().peekable();
        let key = parts.next().expect("name");
        let ty = parts.next().expect("type").as_str();
        let optional = parts.next_if(|p| p.as_rule() == Rule::optional).is_some();
        let default = parts.next_if(|p| p.as_rule() == Rule::default_value);
        let mut data = parts
            .next()
            .map(|p| record(p, 0))
            .transpose()
            .map_err(|e| e.under(key.as_str()))?
            .unwrap_or_default();
        for reserved in ["type", "required", "default"] {
            if data.contains_key(reserved) {
                return Err(Error::new(span(&key), "reserved parameter field")
                    .at(reserved)
                    .under(key.as_str()));
            }
        }
        data.insert("type".into(), ty.into());
        data.insert("required".into(), (!optional && default.is_none()).into());
        if let Some(pair) = default {
            let item = value(pair.into_inner().next().expect("default"), 0)
                .map_err(|e| e.under("default").under(key.as_str()))?;
            data.insert("default".into(), item);
        }
        insert(&mut fields, &key, data.into())?;
    }
    Ok(fields.into())
}
