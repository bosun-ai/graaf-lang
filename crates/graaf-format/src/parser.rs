use super::{Error, SourceMap};
use graaf_schema::{GraphSchema, Kind, Schema};
use serde_json::{Map, Value};
use std::ops::Range;

type Object = Map<String, Value>;

/// The vocabulary an editor can offer at an unfinished identifier.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Expected {
    /// A node variant from the graph schema.
    NodeKind,
    /// A named outgoing route from the graph schema.
    Port,
    /// A parameter type supplied by the host.
    ParameterType,
}

/// Inspect the text before the cursor, including any partly typed word.
/// Uses the document grammar without deserializing data or running graph checks.
/// An earlier syntax error or a cursor inside a string or comment yields `None`.
#[must_use]
pub fn expected<G: GraphSchema>(prefix: &str) -> Option<Expected> {
    let source =
        prefix.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    let word = &prefix[source.len()..];
    if word.starts_with(|c: char| c.is_ascii_digit() || c == '-')
        || matches!(word, "true" | "false" | "null")
    {
        return None;
    }
    let mut parser = Parser::<false>::new(source, &G::SCHEMA);
    let _ = parser.document();
    parser.expected
}

pub fn parse<const MAP: bool>(source: &str, schema: &Schema) -> Result<(Value, SourceMap), Error> {
    let mut parser = Parser::<MAP>::new(source, schema);
    let value = parser.document()?;
    Ok((value, parser.spans))
}

struct Parser<'s, const MAP: bool> {
    source: &'s str,
    at: usize,
    spans: SourceMap,
    schema: &'s Schema,
    expected: Option<Expected>,
}

impl<'s, const MAP: bool> Parser<'s, MAP> {
    fn new(source: &'s str, schema: &'s Schema) -> Self {
        Self {
            source,
            schema,
            at: 0,
            spans: SourceMap::new(),
            expected: None,
        }
    }

    // A final line comment consumes the cursor until the next newline.
    fn cursor_after_trivia(&mut self) -> bool {
        let start = self.at;
        self.trivia();
        self.rest().is_empty()
            && !self.source[start..]
                .rsplit('\n')
                .next()
                .is_some_and(|line| line.contains("//"))
    }

    // The usual success path does not allocate path strings or a source map.
    fn member(base: &str, name: &str) -> String {
        if MAP {
            format!("{base}.{name}")
        } else {
            String::new()
        }
    }

    fn element(base: &str, index: usize) -> String {
        if MAP {
            format!("{base}[{index}]")
        } else {
            String::new()
        }
    }

    fn record(&mut self, path: impl Into<String>, span: Range<usize>) {
        if MAP {
            self.spans.insert(path.into(), span);
        }
    }

    fn separator(&mut self) -> Result<(), Error> {
        let start = self.at;
        if self.take(",")
            || self.at > start
            || self.rest().starts_with('}')
            || self.source[..start].ends_with(char::is_whitespace)
        {
            return Ok(());
        }
        Err(self.error("expected whitespace or ',' between declarations"))
    }

    fn rest(&self) -> &'s str {
        &self.source[self.at..]
    }

    fn trivia(&mut self) {
        loop {
            let text = self.rest().trim_start();
            self.at = self.source.len() - text.len();
            if text.starts_with("//") {
                self.at += text.find('\n').unwrap_or(text.len());
            } else {
                break;
            }
        }
    }

    fn take(&mut self, token: &str) -> bool {
        self.trivia();
        if self.rest().starts_with(token) {
            self.at += token.len();
            return true;
        }
        false
    }

    fn expect(&mut self, token: &str) -> Result<(), Error> {
        if self.take(token) {
            Ok(())
        } else {
            Err(self.error(format!("expected '{token}'")))
        }
    }

    fn error(&self, message: impl Into<String>) -> Error {
        let end = self.at + self.rest().chars().next().map_or(0, char::len_utf8);
        Error::new(self.at..end, message)
    }

    fn identifier(&mut self) -> Result<&'s str, Error> {
        self.trivia();
        let start = self.at;
        if !self
            .rest()
            .starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_')
        {
            return Err(self.error("expected an identifier"));
        }
        while let Some(b) = self.source.as_bytes().get(self.at) {
            if b.is_ascii_alphanumeric()
                || *b == b'_'
                || (*b == b'-' && !self.rest().starts_with("->"))
            {
                self.at += 1;
            } else {
                break;
            }
        }
        Ok(&self.source[start..self.at])
    }

    fn string(&mut self) -> Result<String, Error> {
        self.trivia();
        if self.take("\"\"\"") {
            let text = self.rest();
            let end = text
                .find("\"\"\"")
                .ok_or_else(|| self.error("unterminated block string"))?;
            self.at += end + 3;
            return Ok(block(&text[..end]));
        }
        let mut reader = serde_json::Deserializer::from_str(self.rest()).into_iter::<String>();
        let text = reader
            .next()
            .ok_or_else(|| self.error("expected a string"))?
            .map_err(|e| self.error(e.to_string()))?;
        self.at += reader.byte_offset();
        Ok(text)
    }

    fn key(&mut self) -> Result<String, Error> {
        self.trivia();
        if self.rest().starts_with('"') {
            self.string()
        } else {
            self.identifier().map(str::to_owned)
        }
    }

    fn document(&mut self) -> Result<Value, Error> {
        let s = self.schema;
        self.take("\u{feff}");
        let ty = self.identifier()?;
        if ty != s.name {
            return Err(Error::new(
                self.at - ty.len()..self.at,
                format!("expected graph type '{}'", s.name),
            ));
        }
        self.expect("{")?;
        let mut root = Object::new();
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        while !self.take("}") {
            let start = self.at;
            let name = self.identifier()?;
            let mut name_span = start..self.at;
            self.trivia();
            let explicit = name == "node"
                && self
                    .rest()
                    .starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_');
            let name = if explicit {
                let pos = self.at;
                let id = self.identifier()?;
                name_span = pos..self.at;
                id
            } else {
                name
            };
            if explicit {
                self.expect(":")?;
            }
            if !explicit && s.parameters.contains(&name) && self.rest().starts_with('{') {
                let parameters = self.parameters(name)?;
                insert(&mut root, name, parameters, name_span)?;
            } else if !explicit && !self.take(":") {
                self.connections(name, name_span, &mut edges)?;
            } else if !explicit && name == "entry" && s.entry.is_some() {
                let key = s.entry.unwrap_or("entry");
                self.trivia();
                let pos = self.at;
                let id = self.identifier()?;
                self.record(key, pos..self.at);
                insert(&mut root, key, id.into(), name_span)?;
            } else {
                if self.cursor_after_trivia()
                    && (explicit
                        || !(s.header.contains(&name)
                            || s.footer.contains(&name)
                            || s.parameters.contains(&name)))
                {
                    self.expected = Some(Expected::NodeKind);
                }
                if explicit || self.rest().starts_with(|ch: char| ch.is_ascii_uppercase()) {
                    let pos = self.at;
                    let kind = self.identifier()?;
                    let kind = s.kinds.iter().find(|k| k.name == kind).ok_or_else(|| {
                        Error::new(pos..self.at, format!("unknown node kind '{kind}'"))
                    })?;
                    let node = self.node(name, name_span, *kind, nodes.len())?;
                    nodes.push(node);
                } else {
                    if name == s.nodes || name == s.edges || Some(name) == s.entry {
                        return Err(Error::new(
                            name_span,
                            format!("reserved graph field '{name}'"),
                        ));
                    }
                    let data = self.value(name, 0)?;
                    insert(&mut root, name, data, name_span)?;
                }
            }
            self.separator()?;
        }
        self.trivia();
        if !self.rest().is_empty() {
            return Err(self.error("unexpected text after graph"));
        }
        root.insert(s.nodes.into(), nodes.into());
        root.insert(s.edges.into(), edges.into());
        Ok(root.into())
    }

    fn node(
        &mut self,
        name: &str,
        span: Range<usize>,
        kind: Kind,
        i: usize,
    ) -> Result<Value, Error> {
        let s = self.schema;
        let path = Self::element(s.nodes, i);
        self.record(Self::member(&path, s.id), span.clone());
        let action = s
            .action
            .map_or_else(|| path.clone(), |a| Self::member(&path, a));
        let field = Self::member(&action, kind.field);
        let mut record = Object::new();
        let payload = if kind.unit {
            Value::String(kind.field.into())
        } else {
            let value = if self.take("(") {
                let data = self.value(&field, 0)?;
                self.expect(")")?;
                data
            } else {
                let pos = self.at;
                let data = self.object(&field, 0)?;
                self.record(field, pos..self.at);
                Value::Object(data)
            };
            Value::Object(Map::from_iter([(kind.field.to_owned(), value)]))
        };
        if let Some(key) = s.action {
            record.insert(key.to_owned(), payload);
        } else if let Value::Object(fields) = payload {
            record = fields;
        } else {
            return Err(Error::new(
                span,
                "a unit variant requires a named kind field",
            ));
        }
        record.insert(s.id.to_owned(), name.into());
        let mark = self.at;
        for (key, value) in self.metadata(&path)? {
            if s.action.is_none() && s.kinds.iter().any(|k| k.field == key) {
                return Err(Error::new(
                    mark..self.at,
                    "node metadata cannot change its kind",
                ));
            }
            insert(&mut record, &key, value, mark..self.at)?;
        }
        self.record(path, span.start..self.at);
        Ok(record.into())
    }

    fn metadata(&mut self, path: &str) -> Result<Object, Error> {
        let mark = self.at;
        self.trivia();
        if self.rest().starts_with("with") && self.identifier()? == "with" {
            self.trivia();
            if self.rest().starts_with('{') {
                return self.object(path, 0);
            }
        }
        self.at = mark;
        Ok(Object::new())
    }

    fn parameters(&mut self, group: &str) -> Result<Value, Error> {
        let start = self.at;
        self.expect("{")?;
        let mut params = Object::new();
        while !self.take("}") {
            let at = self.at;
            let name = self.key()?;
            let path = Self::member(group, &name);
            let key = at..self.at;
            self.expect(":")?;
            if self.cursor_after_trivia() {
                self.expected = Some(Expected::ParameterType);
            }
            let ty_at = self.at;
            let ty = self.identifier()?;
            self.record(Self::member(&path, "type"), ty_at..self.at);
            let optional = self.take("?");
            let mut parameter = Object::new();
            if !optional && self.take("=") {
                let value = self.value(&Self::member(&path, "default"), 0)?;
                parameter.insert("default".into(), value);
            }
            let required = !optional && !parameter.contains_key("default");
            parameter.insert("type".into(), ty.into());
            parameter.insert("required".into(), required.into());
            for (field, value) in self.metadata(&path)? {
                if matches!(field.as_str(), "type" | "required" | "default") {
                    return Err(Error::new(
                        at..self.at,
                        format!("'{field}' belongs in the parameter declaration"),
                    ));
                }
                parameter.insert(field, value);
            }
            self.record(path, at..self.at);
            insert(&mut params, &name, parameter.into(), key)?;
            self.separator()?;
        }
        self.record(group, start..self.at);
        Ok(params.into())
    }

    fn connections(
        &mut self,
        mut source: &'s str,
        mut span: Range<usize>,
        edges: &mut Vec<Value>,
    ) -> Result<(), Error> {
        let s = self.schema;
        loop {
            let port = if self.take(".") {
                if self.cursor_after_trivia() {
                    self.expected = Some(Expected::Port);
                }
                let start = self.at;
                let name = self.identifier()?;
                let kind =
                    s.ports.iter().find(|p| p.name == name).ok_or_else(|| {
                        Error::new(start..self.at, format!("unknown port '{name}'"))
                    })?;
                Some((kind.field, start..self.at))
            } else {
                None
            };
            self.expect("->")?;
            self.trivia();
            let target_start = self.at;
            let target = self.identifier()?;
            let target_span = target_start..self.at;
            let path = Self::element(s.edges, edges.len());
            let mut props = if self.take("{") {
                self.at -= 1;
                self.object(&path, 0)?
            } else {
                Object::new()
            };
            if let (Some(key), Some((field, pos))) = (s.port, port) {
                insert(&mut props, key, field.into(), pos.clone())?;
                self.record(Self::member(&path, key), pos);
            }
            insert(&mut props, s.from, source.into(), span.clone())?;
            insert(&mut props, s.to, target.into(), target_span.clone())?;
            self.record(Self::member(&path, s.from), span.clone());
            self.record(Self::member(&path, s.to), target_span.clone());
            self.record(path, span.start..self.at);
            edges.push(Value::Object(props));
            self.trivia();
            if !self.rest().starts_with("->") && !self.rest().starts_with('.') {
                return Ok(());
            }
            source = target;
            span = target_span;
        }
    }

    fn object(&mut self, path: &str, depth: usize) -> Result<Object, Error> {
        self.expect("{")?;
        let mut map = Object::new();
        while !self.take("}") {
            let start = self.at;
            let key = self.key()?;
            let end = self.at;
            self.expect(":")?;
            let val = self.value(&Self::member(path, &key), depth + 1)?;
            insert(&mut map, &key, val, start..end)?;
            self.separator()?;
        }
        Ok(map)
    }

    fn value(&mut self, path: &str, depth: usize) -> Result<Value, Error> {
        if depth > 64 {
            return Err(self.error("data nested more than 64 levels"));
        }
        self.trivia();
        let start = self.at;
        let data = match self.rest().as_bytes().first() {
            Some(b'{') => Value::Object(self.object(path, depth)?),
            Some(b'[') => {
                self.at += 1;
                let mut output = Vec::new();
                while !self.take("]") {
                    output.push(self.value(&Self::element(path, output.len()), depth + 1)?);
                    if !self.take(",") && !self.rest().starts_with(']') {
                        return Err(self.error("expected ',' between list elements"));
                    }
                }
                Value::Array(output)
            }
            Some(b'"') => Value::String(self.string()?),
            Some(b'-' | b'0'..=b'9') => {
                let end = self
                    .rest()
                    .find(|ch: char| !matches!(ch, '0'..='9' | '-' | '+' | '.' | 'e' | 'E'))
                    .unwrap_or(self.rest().len());
                let number = serde_json::from_str(&self.rest()[..end])
                    .map_err(|_| self.error("invalid number"))?;
                self.at += end;
                number
            }
            _ if self.take("true") => Value::Bool(true),
            _ if self.take("false") => Value::Bool(false),
            _ if self.take("null") => Value::Null,
            _ => {
                return Err(
                    self.error("expected a quoted string, number, boolean, null, list or record")
                );
            }
        };
        self.record(path, start..self.at);
        Ok(data)
    }
}

fn insert(map: &mut Object, key: &str, value: Value, span: Range<usize>) -> Result<(), Error> {
    if map.insert(key.into(), value).is_some() {
        return Err(Error::new(span, format!("duplicate field '{key}'")));
    }
    Ok(())
}

fn block(text: &str) -> String {
    let Some(body) = text
        .strip_prefix("\r\n")
        .or_else(|| text.strip_prefix('\n'))
    else {
        return text.into();
    };
    let Some((lines, indent)) = body.rsplit_once('\n') else {
        return body.into();
    };
    if !indent.trim().is_empty() {
        return body.into();
    }
    let mut result = String::with_capacity(lines.len());
    for (index, line) in lines.split('\n').enumerate() {
        if index != 0 {
            result.push('\n');
        }
        // Every line, including the last, was followed by the block's line break.
        let line = line.strip_suffix('\r').unwrap_or(line);
        result.push_str(line.strip_prefix(indent).unwrap_or(line));
    }
    result
}
