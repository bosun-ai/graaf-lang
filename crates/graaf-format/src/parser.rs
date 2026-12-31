use super::decode::Decode;
use super::{
    Error, SourceMap,
    de::{Document, Edge, Node, Object},
};
use graaf_schema::Tag;
use graaf_schema::{Declaration, GraphSchema, Payload, SchemaInfo};
use serde_json::Value;
use std::ops::Range;

/// What an editor can suggest for the prefix passed to [`expected`].
///
/// For `Key` and `Value`, look up the serialized path in the host's data
/// schema. Paths can refer to fields nested inside a node or edge payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Expected<'s> {
    /// A node variant, unless the host recognizes an ordinary root field.
    /// Explicit `node` declarations never have an alternative field.
    NodeKind {
        /// Possible root field name, or `None` after an explicit `node`.
        field: Option<&'s str>,
    },
    /// A producer ID after the requires keyword.
    Requirement(Vec<&'s str>),
    /// A named result from the producer. Routing-only labels are excluded.
    Outcome,
    /// A named outgoing route from the graph schema.
    Port,
    /// Compatible names after a dash, filtered by any known source kind.
    EdgeKind(Vec<&'s str>),
    /// Previously declared IDs with compatible endpoint kinds after an arrow.
    /// The editor filters partial words. Graph policies still apply at parse time.
    EdgeTarget(Vec<&'s str>),
    /// Compatible outcomes when a producer has restricted results.
    Outcomes(Vec<&'static str>),
    /// A type name for an entry in this graph field.
    FieldType(&'s str),
    /// A property name in a record. Offer the remaining keys from the host schema.
    Key {
        /// Serialized path of the enclosing record, or an empty string at the root.
        path: String,
        /// Keys already supplied by the author or by the enclosing syntax.
        excluded: Vec<String>,
    },
    /// A scalar, record or list element at this Serde path.
    Value(String),
}

/// Ask which tokens can follow the text up to the cursor.
///
/// Include the partly typed word in `prefix`. The parser needs only the
/// schema and the prefix. It skips deserialization and graph checks.
/// Returns `None` when there is no suggestion, including inside a string
/// or comment and after a syntax error.
///
/// # Examples
///
/// This uses the `Map` type from [`from_str`](crate::from_str).
///
/// ```
/// # #[derive(graaf::GraphSchema)]
/// # struct Map { #[graaf(nodes)] stops: Vec<Stop>, #[graaf(edges)] routes: Vec<Route> }
/// # #[derive(graaf::Node)]
/// # struct Stop { #[graaf(id)] id: String, #[graaf(kind)] kind: Place }
/// # #[derive(graaf::NodeKind)]
/// # enum Place { Park, Pier }
/// # #[derive(graaf::Edge)]
/// # struct Route { #[graaf(from)] from: String, #[graaf(to)] to: String }
///
/// use graaf::{Expected, expected};
///
/// let hint = expected::<Map>("Map { lake: Pa");
/// assert_eq!(hint, Some(Expected::NodeKind { field: Some("lake") }));
/// let targets = expected::<Map>("Map { lake: Park dock: Pier lake -> do");
/// assert_eq!(targets, Some(Expected::EdgeTarget(vec!["lake", "dock"])));
/// assert_eq!(expected::<Map>("Map { // lake: Pa"), None);
/// ```
#[must_use]
pub fn expected<G: GraphSchema>(prefix: &str) -> Option<Expected<'_>> {
    expected_with(prefix, &G::SCHEMA)
}

pub(super) fn expected_with<'s, V: Decode>(prefix: &'s str, schema: &'s V) -> Option<Expected<'s>> {
    let source =
        prefix.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    let word = &prefix[source.len()..];
    let source = if word.starts_with('-') && !word.starts_with("--") {
        &prefix[..=source.len()]
    } else if word.starts_with(|c: char| c.is_ascii_digit())
        || matches!(word, "true" | "false" | "null")
    {
        return None;
    } else {
        source
    };
    let mut parser = Parser::<V, false, false, true>::new(source, schema);
    let _ = parser.document();
    parser.expected
}

/// Read the graph syntax before typed decoding. `MAP` records field locations
/// and `SYNTAX` retains the token boundaries needed by the editor.
pub(super) fn parse<'s, const MAP: bool, const SYNTAX: bool, V: Decode>(
    source: &'s str,
    schema: &'s V,
) -> Result<(Document<'s, V>, SourceMap, crate::syntax::Syntax), Error> {
    let mut parser = Parser::<V, MAP, SYNTAX>::new(source, schema);
    let value = parser.document()?;
    Ok((value, parser.spans, parser.syntax))
}

/// Locate the graph type so a host can select a registered schema.
///
/// Skip the optional byte order mark, whitespace and line comments. The
/// returned range addresses UTF-8 bytes. The rest of the file is unchecked.
///
/// ```
/// let source = "// network\n  City {";
/// let name = graaf::graph_name_span(source)?;
/// assert_eq!(&source[name], "City");
/// # Ok::<(), graaf::Error>(())
/// ```
///
/// # Errors
///
/// Return an [`Error`] at the first missing or invalid identifier.
pub fn graph_name_span(source: &str) -> Result<Range<usize>, Error> {
    Parser::<(), false>::new(source, &()).graph_name_span()
}

struct Parser<'s, V, const MAP: bool, const SYNTAX: bool = false, const COMPLETE: bool = false> {
    syntax: crate::syntax::Syntax,
    source: &'s str,
    at: usize,
    spans: SourceMap,
    schema: &'s V,
    expected: Option<Expected<'s>>,
    in_comment: bool,
}

impl<'s, V, const MAP: bool, const SYNTAX: bool, const COMPLETE: bool>
    Parser<'s, V, MAP, SYNTAX, COMPLETE>
{
    fn new(source: &'s str, schema: &'s V) -> Self {
        Self {
            source,
            schema,
            at: 0,
            spans: SourceMap::new(),
            syntax: crate::syntax::Syntax::default(),
            expected: None,
            in_comment: false,
        }
    }

    fn at_cursor(&self) -> bool {
        COMPLETE && self.rest().is_empty() && !self.in_comment
    }

    fn cursor_after_trivia(&mut self) -> bool {
        self.trivia();
        self.at_cursor()
    }

    // The usual success path does not allocate path strings or a source map.
    fn member(base: &str, name: &str) -> String {
        if MAP || COMPLETE {
            let mut path = base.to_owned();
            crate::Segment::Key(name).push(&mut path);
            path
        } else {
            String::new()
        }
    }

    fn row(field: &str, index: usize) -> String {
        if MAP || COMPLETE {
            crate::Segment::path(&[crate::Segment::Field(field), crate::Segment::Index(index)])
        } else {
            String::new()
        }
    }

    fn element(base: &str, index: usize) -> String {
        if MAP || COMPLETE {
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
                let start = self.at;
                self.at += text.find('\n').unwrap_or(text.len());
                // Lookahead for optional clauses can consume the same comment twice.
                if COMPLETE && self.at == self.source.len() {
                    self.in_comment = true;
                }
                if SYNTAX && self.syntax.comments.last().is_none_or(|r| r.start < start) {
                    self.syntax.comments.push(start..self.at);
                }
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

    fn graph_name_span(&mut self) -> Result<Range<usize>, Error> {
        self.take("\u{feff}");
        let ty = self.identifier()?;
        Ok(self.at - ty.len()..self.at)
    }
}

impl<'s, V: Decode, const MAP: bool, const SYNTAX: bool, const COMPLETE: bool>
    Parser<'s, V, MAP, SYNTAX, COMPLETE>
{
    fn string(&mut self) -> Result<String, Error> {
        self.trivia();
        let folded = self.rest().starts_with(">\"\"\"");
        if folded || self.rest().starts_with("\"\"\"") {
            self.at += usize::from(folded);
            let fence = crate::block::delimiter(self.rest());
            self.at += fence.len();
            let text = self.rest();
            let end = text
                .find(fence)
                .ok_or_else(|| self.error("unterminated block string"))?;
            self.at += end + fence.len();
            return Ok(crate::block::read(&text[..end], folded));
        }
        let mut reader = serde_json::Deserializer::from_str(self.rest()).into_iter::<String>();
        let text = reader
            .next()
            .ok_or_else(|| self.error("expected a string"))?
            .map_err(|e| self.error(e.to_string()).with_source(e))?;
        self.at += reader.byte_offset();
        Ok(text)
    }

    fn key(&mut self) -> Result<String, Error> {
        self.trivia();
        if self.rest().starts_with('"') || self.rest().starts_with(">\"\"\"") {
            self.string()
        } else {
            self.identifier().map(str::to_owned)
        }
    }

    // A following declaration or closing delimiter belongs to the next
    // token. Point at the field whose value is missing instead.
    fn value_missing(&self) -> bool {
        let rest = self.rest();
        rest.is_empty()
            || rest.starts_with([',', '}'])
            || (rest.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                && rest
                    .trim_start_matches(|c: char| {
                        c.is_ascii_alphanumeric() || matches!(c, '_' | '-')
                    })
                    .trim_start()
                    .starts_with(':'))
    }

    fn require_value(&self, key: Range<usize>) -> Result<(), Error> {
        if self.value_missing() {
            return Err(Error::new(key, "expected a value after ':'"));
        }
        Ok(())
    }

    fn header(&mut self) -> Result<(), Error> {
        let name = self.schema.name();
        let range = self.graph_name_span()?;
        if &self.source[range.clone()] != name {
            return Err(Error::new(range, format!("expected graph type '{name}'")));
        }
        self.record("$", range);
        self.expect("{")
    }

    fn root_keys(&self, graph: &Document<'_, V>) -> Expected<'s> {
        let s = self.schema.layout();
        let mut excluded = vec![s.nodes.to_owned(), s.edges.to_owned()];
        if let Some(key) = s.entry.filter(|&key| key != "entry") {
            excluded.push(key.to_owned());
        }
        if graph.entry.is_some() {
            excluded.push("entry".to_owned());
        }
        excluded.extend(graph.fields.keys().map(|name| {
            s.fields
                .resolve(name)
                .map_or(name.as_str(), |m| m.output)
                .to_owned()
        }));
        Expected::Key {
            path: String::new(),
            excluded,
        }
    }

    fn document(&mut self) -> Result<Document<'s, V>, Error> {
        self.header()?;
        let s = self.schema.layout();
        let mut graph = Document::default();
        if SYNTAX {
            self.syntax.body.start = self.at;
        }
        while !self.take("}") {
            if self.at_cursor() {
                self.expected = Some(self.root_keys(&graph));
            }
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
                self.expect(":")
                    .map_err(|e| e.at(&Self::row(s.nodes, graph.nodes.len())))?;
            }
            if !explicit && self.rest().starts_with('{') {
                self.graph_field(&mut graph.fields, name, name_span, true)?;
            } else if !explicit && !self.take(":") {
                self.connections(name, name_span, &mut graph)
                    .map_err(|e| e.at(&Self::row(s.edges, graph.edges.len())))?;
            } else if !explicit && name == "entry" && s.entry.is_some() {
                let key = Self::member("", s.entry.unwrap_or("entry"));
                self.trivia();
                self.require_value(name_span.clone())
                    .map_err(|e| e.at(&key))?;
                let pos = self.at;
                let id = self.identifier().map_err(|e| e.at(&key))?;
                self.record(&key, pos..self.at);
                if graph.entry.replace(id).is_some() {
                    return Err(Error::new(name_span, "duplicate entry").at(&key));
                }
            } else {
                if self.cursor_after_trivia() {
                    let group = s.fields.resolve(name);
                    let known =
                        s.header.contains(&name) || s.footer.contains(&name) || group.is_some();
                    self.expected = Some(if known && !explicit {
                        Expected::Value(Self::member("", group.map_or(name, |map| map.output)))
                    } else {
                        Expected::NodeKind {
                            field: (!explicit).then_some(name),
                        }
                    });
                }
                self.require_value(name_span.clone())
                    .map_err(|e| e.at(name))?;
                if explicit || self.rest().starts_with(|ch: char| ch.is_ascii_uppercase()) {
                    let pos = self.at;
                    let kind = self
                        .identifier()
                        .map_err(|e| e.at(&Self::row(s.nodes, graph.nodes.len())))?;
                    let kind = self.schema.kind(kind).ok_or_else(|| {
                        Error::new(pos..self.at, format!("unknown node kind '{kind}'"))
                            .at(&Self::row(s.nodes, graph.nodes.len()))
                    })?;
                    let node = self
                        .node(name, name_span, kind, &graph.nodes)
                        .map_err(|e| e.at(&Self::row(s.nodes, graph.nodes.len())))?;
                    if SYNTAX && explicit {
                        self.record(Self::row(s.nodes, graph.nodes.len()), start..self.at);
                    }
                    graph.nodes.push(node);
                } else {
                    self.graph_field(&mut graph.fields, name, name_span, false)?;
                }
            }
            self.separator()?;
        }
        if SYNTAX {
            self.syntax.body.end = self.at - 1;
        }
        self.trivia();
        if !self.rest().is_empty() {
            return Err(self.error("unexpected text after graph"));
        }
        Ok(graph)
    }

    fn graph_field(
        &mut self,
        data: &mut Object,
        name: &str,
        span: Range<usize>,
        compact: bool,
    ) -> Result<(), Error> {
        let s = self.schema.layout();
        let group = s.fields.resolve(name);
        let field = group.map_or(name, |map| map.output);
        let path = Self::member("", field);
        if field == s.nodes || field == s.edges || Some(field) == s.entry {
            return Err(Error::new(span, format!("reserved graph field '{name}'")).at(&path));
        }
        let value = if compact {
            let Some(map) = group else {
                return Err(
                    Error::new(span, format!("expected ':' after field '{name}'")).at(&path),
                );
            };
            if SYNTAX {
                self.syntax.groups.push((self.at, span.clone()));
            }
            self.declarations(map.output, map.declaration, &path)
                .map_err(|e| e.at(&path))?
        } else {
            if SYNTAX {
                self.syntax.keys.push((self.at, span.clone()));
            }
            self.value(&path, 0)?
        };
        let input = group.map_or(name, |map| map.input);
        insert(data, input, value, span).map_err(|e| e.at(&path))
    }

    fn node(
        &mut self,
        name: &'s str,
        span: Range<usize>,
        kind: &'s V::Kind,
        prior: &[V::Node<'s>],
    ) -> Result<V::Node<'s>, Error> {
        let s = self.schema.layout();
        let path = Self::row(s.nodes, prior.len());
        self.record(Self::member(&path, s.id), span.clone());
        let action = s
            .action
            .map_or_else(|| path.clone(), |a| Self::member(&path, a));
        let field = Self::member(&action, kind.field());
        let kind_span = self.at - kind.name().len()..self.at;
        if s.action.is_some() {
            self.record(action, kind_span.clone());
        }
        let payload = if kind.payload() == Payload::Unit {
            if s.action.is_none() {
                return Err(Error::new(
                    span,
                    "a unit variant requires a named kind field",
                ));
            }
            self.trivia();
            if self.rest().starts_with(['(', '{']) {
                return Err(self
                    .error(format!("'{}' takes no payload", kind.name()))
                    .at(&field));
            }
            self.at = kind_span.end;
            None
        } else if let Some(arg) = kind.positional().filter(|_| self.take("(")) {
            let start = self.at - 1;
            let path = Self::member(&field, arg.field);
            let value = self.value(&path, 1)?;
            self.expect(")").map_err(|e| e.at(&path))?;
            let mut data = Object::new();
            data.insert(arg.field.into(), value);
            let end = self.at;
            self.trivia();
            if self.rest().starts_with('{') {
                self.object_into(&field, 0, Fields::Data, &mut data, arg.aliases)?;
            } else {
                self.at = end;
            }
            self.record(field, start..self.at);
            Some(Value::Object(data))
        } else if self.take("(") {
            let value = self.value(&field, 0)?;
            self.expect(")").map_err(|e| e.at(&field))?;
            Some(value)
        } else {
            let pos = self.at;
            if !self.rest().starts_with('{') {
                return Err(
                    Error::new(kind_span, "expected a node payload in '(' or '{'").at(&field),
                );
            }
            if SYNTAX {
                self.syntax.keys.push((pos, kind_span));
            }
            let data = self
                .object(&field, 0, Fields::Data)
                .map_err(|e| e.at(&field))?;
            self.record(field, pos..self.at);
            Some(Value::Object(data))
        };
        let requirement = self.requirement(&path, prior)?;
        let fields = self.metadata(&path, Fields::Node)?;
        self.record(path, span.start..self.at);
        self.schema
            .node(Node {
                id: name,
                kind,
                // Completion only needs IDs and kinds. A type error in a
                // previous row must not hide hints at the cursor.
                payload: payload.filter(|_| !COMPLETE),
                requirement,
                metadata: (!COMPLETE && !fields.is_empty()).then(|| Box::new(fields)),
            })
            .map_err(|error| self.row_error(error, s.nodes, prior.len()))
    }

    fn row_error(&self, error: Error, field: &str, index: usize) -> Error {
        if MAP {
            error
                .under(&Self::row(field, index))
                .locate(self.source, &self.spans, &self.syntax)
        } else {
            error
        }
    }

    fn requirement(
        &mut self,
        node: &str,
        prior: &[V::Node<'s>],
    ) -> Result<Option<Box<Value>>, Error> {
        let mark = self.at;
        self.trivia();
        if !self.rest().starts_with("requires") || self.identifier()? != "requires" {
            self.at = mark;
            return Ok(None);
        }
        let separated = self.at - "requires".len() > mark;
        let cursor = self.cursor_after_trivia();
        // Keep "requires" available as an ordinary node ID.
        if self.rest().starts_with([':', '.', '-']) {
            self.at = mark;
            return Ok(None);
        }
        let key = self.schema.layout().requires.ok_or_else(|| {
            Error::new(mark..self.at, "this schema has no requirement field").at(node)
        })?;
        let path = Self::member(node, key);
        if !separated {
            return Err(Error::new(mark..self.at, "expected whitespace before requires").at(&path));
        }
        let start = self.at;
        let value = if self.take("[") {
            let mut list = Vec::new();
            while !self.take("]") {
                let item = Self::element(&path, list.len());
                let cursor = self.cursor_after_trivia();
                list.push(self.fact(&item, prior, cursor)?);
                if !self.take(",") && !self.rest().starts_with(']') {
                    return Err(self.error("expected ',' between facts").at(&path));
                }
            }
            if list.is_empty() {
                return Err(Error::new(start..self.at, "expected at least one fact").at(&path));
            }
            self.record(path, start..self.at);
            Value::Array(list)
        } else {
            self.fact(&path, prior, cursor)?
        };
        Ok(Some(Box::new(value)))
    }

    fn fact(&mut self, path: &str, prior: &[V::Node<'s>], cursor: bool) -> Result<Value, Error> {
        if cursor {
            self.expected = Some(Expected::Requirement(
                prior.iter().map(V::node_names).map(|(id, _)| id).collect(),
            ));
        }
        let start = self.at;
        let producer = self.identifier().map_err(|e| e.at(path))?;
        self.expect(".").map_err(|e| e.at(path))?;
        let (port, _) = self
            .edge_kind(producer, prior, Expected::Outcome)
            .map_err(|e| e.at(path))?;
        self.record(path, start..self.at);
        Ok(Value::String(format!("{producer}.{}", port.name())))
    }

    fn edge_kind(
        &mut self,
        source: &str,
        nodes: &[V::Node<'s>],
        expected: Expected<'s>,
    ) -> Result<(&'s V::Arrow, Range<usize>), Error> {
        let dotted = expected == Expected::Port;
        let vocabulary = match expected {
            Expected::Port => "port",
            Expected::Outcome => "outcome",
            _ => "edge kind",
        };
        if self.cursor_after_trivia() {
            let kind = Self::source_kind(nodes, source);
            self.expected = Some(self.schema.choices(kind, expected));
        }
        let start = self.at;
        let name = self.identifier()?;
        let kind = self
            .schema
            .arrow(name)
            .ok_or_else(|| Error::new(start..self.at, format!("unknown {vocabulary} '{name}'")))?;
        if dotted && !kind.supports_dot() {
            return Err(Error::new(
                start..self.at,
                format!("write the edge kind '{name}' on the arrow"),
            ));
        }
        Ok((kind, start..self.at))
    }

    fn metadata(&mut self, path: &str, fields: Fields) -> Result<Object, Error> {
        let mark = self.at;
        self.trivia();
        if self.rest().starts_with("with") && self.identifier()? == "with" {
            self.trivia();
            if self.rest().starts_with('{') {
                return self.object(path, 0, fields);
            }
        }
        self.at = mark;
        Ok(Object::new())
    }

    fn declarations(
        &mut self,
        field: &'static str,
        fields: &'static Declaration,
        group: &str,
    ) -> Result<Value, Error> {
        let start = self.at;
        self.expect("{")?;
        let mut entries = Object::new();
        while !self.take("}") {
            let at = self.at;
            let name = self.key()?;
            let path = Self::member(group, &name);
            let key = at..self.at;
            self.expect(":").map_err(|e| e.at(&path))?;
            if self.cursor_after_trivia() {
                self.expected = Some(Expected::FieldType(field));
            }
            let ty_at = self.at;
            let type_path = Self::member(&path, fields.ty);
            self.require_value(key.clone())
                .map_err(|e| e.at(&type_path))?;
            let ty = self.identifier().map_err(|e| e.at(&type_path))?;
            let mut marker = ty_at..self.at;
            if SYNTAX {
                self.syntax.declarations.push((ty_at, fields));
            }
            self.record(type_path, marker.clone());
            let optional = self.take("?");
            if optional {
                marker = self.at - 1..self.at;
            }
            let mut entry = Object::new();
            let has_default = self.take("=");
            if has_default {
                marker = self.at - 1..self.at;
                let default = Self::member(&path, fields.default);
                if optional {
                    return Err(
                        Error::new(marker, "a default already makes a field optional").at(&default),
                    );
                }
                if self.cursor_after_trivia() {
                    self.expected = Some(Expected::Value(default.clone()));
                }
                if self.value_missing() {
                    return Err(Error::new(marker, "expected a value after '='").at(&default));
                }
                let value = self.value(&default, 0)?;
                if value.is_string() && self.rest().trim_start().starts_with(':') {
                    return Err(Error::new(marker, "expected a value after '='").at(&default));
                }
                entry.insert(fields.default.into(), value);
            }
            self.record(Self::member(&path, fields.required), marker);
            entry.insert(fields.ty.into(), ty.into());
            entry.insert(fields.required.into(), (!optional && !has_default).into());
            entry.extend(self.metadata(&path, Fields::Declaration(fields))?);
            insert(&mut entries, &name, entry.into(), key).map_err(|e| e.at(&path))?;
            self.record(path, at..self.at);
            self.separator()?;
        }
        self.record(group, start..self.at);
        Ok(entries.into())
    }

    fn source_kind(nodes: &[V::Node<'s>], source: &str) -> Option<&'s str> {
        nodes
            .iter()
            .map(V::node_names)
            .find_map(|(id, kind)| (id == source).then_some(kind))
    }

    fn edge_targets(
        &self,
        source: &str,
        port: Option<&V::Arrow>,
        nodes: &[V::Node<'s>],
    ) -> Expected<'s> {
        let kind = port.or_else(|| self.schema.arrow(self.schema.layout().default_port?));
        let source = Self::source_kind(nodes, source);
        Expected::EdgeTarget(
            nodes
                .iter()
                .map(V::node_names)
                .filter(|(_, target)| {
                    kind.is_none_or(|edge| self.schema.accepts(edge, source, target))
                })
                .map(|(id, _)| id)
                .collect(),
        )
    }

    fn connections(
        &mut self,
        mut source: &'s str,
        mut span: Range<usize>,
        graph: &mut Document<'s, V>,
    ) -> Result<(), Error> {
        let s = self.schema.layout();
        let mut previous_end = span.end;
        loop {
            let path = Self::row(s.edges, graph.edges.len());
            let kind_path = Self::member(&path, s.port.unwrap_or("port"));
            self.trivia();
            let arrow = self.at;
            let (port, payload) = if self.take("->") {
                if s.kind_required {
                    return Err(Error::new(arrow..self.at, "expected a named edge").at(&kind_path));
                }
                (None, None)
            } else {
                let expected = if self.take(".") {
                    Expected::Port
                } else if arrow > previous_end && self.take("-") {
                    Expected::EdgeKind(Vec::new())
                } else {
                    return Err(self.error("expected '->' or '-kind->'").at(&path));
                };
                let (kind, pos) = self
                    .edge_kind(source, &graph.nodes, expected)
                    .map_err(|e| e.at(&kind_path))?;
                self.record(&kind_path, pos);
                let payload = self.edge_payload(kind, &kind_path)?;
                self.expect("->").map_err(|e| e.at(&kind_path))?;
                (Some(kind), payload)
            };
            let arrow_span = arrow..self.at;
            if self.cursor_after_trivia() {
                self.expected = Some(self.edge_targets(source, port, &graph.nodes));
            }
            if self.value_missing() {
                return Err(Error::new(arrow_span, "expected an edge target")
                    .at(&Self::member(&path, s.to)));
            }
            if SYNTAX {
                self.syntax.arrows.push(arrow_span);
            }
            let target_start = self.at;
            let target = self
                .identifier()
                .map_err(|e| e.at(&Self::member(&path, s.to)))?;
            let target_span = target_start..self.at;
            self.trivia();
            let metadata = if self.rest().starts_with('{') {
                let props = self
                    .object(
                        &path,
                        0,
                        Fields::Edge {
                            named: port.is_some(),
                        },
                    )
                    .map_err(|e| e.at(&path))?;
                Some(Box::new(props))
            } else {
                None
            };
            previous_end = if metadata.is_some() {
                self.at
            } else {
                target_span.end
            };
            self.record(Self::member(&path, s.from), span.clone());
            self.record(Self::member(&path, s.to), target_span.clone());
            self.record(path, span.start..previous_end);
            let edge = self
                .schema
                .edge(Edge {
                    from: source,
                    to: target,
                    port,
                    payload: payload.filter(|_| !COMPLETE).map(Box::new),
                    metadata: metadata.filter(|_| !COMPLETE),
                })
                .map_err(|error| self.row_error(error, s.edges, graph.edges.len()))?;
            graph.edges.push(edge);
            self.trivia();
            if !self.rest().starts_with(['-', '.']) {
                return Ok(());
            }
            source = target;
            span = target_span;
        }
    }

    fn edge_payload(&mut self, kind: &V::Arrow, path: &str) -> Result<Option<Value>, Error> {
        let field = Self::member(path, kind.field());
        self.trivia();
        let start = self.at;
        match kind.payload() {
            Payload::Unit => Ok(None),
            Payload::Newtype => {
                self.expect("(").map_err(|e| e.at(&field))?;
                let value = self.value(&field, 0)?;
                self.expect(")").map_err(|e| e.at(&field))?;
                Ok(Some(value))
            }
            Payload::Record => {
                let value = self
                    .object(&field, 0, Fields::Data)
                    .map_err(|e| e.at(&field))?;
                self.record(field, start..self.at);
                Ok(Some(Value::Object(value)))
            }
        }
    }

    fn object(&mut self, path: &str, depth: usize, fields: Fields) -> Result<Object, Error> {
        let mut map = Object::new();
        self.object_into(path, depth, fields, &mut map, &[])?;
        Ok(map)
    }

    fn object_into(
        &mut self,
        path: &str,
        depth: usize,
        fields: Fields,
        map: &mut Object,
        aliases: &[&str],
    ) -> Result<(), Error> {
        self.expect("{")?;
        while !self.take("}") {
            if self.at_cursor() {
                let excluded = fields
                    .reserved(self.schema.layout())
                    .map(str::to_owned)
                    .chain(map.keys().cloned())
                    .collect();
                self.expected = Some(Expected::Key {
                    path: path.into(),
                    excluded,
                });
            }
            let start = self.at;
            let key = self.key()?;
            let end = self.at;
            let field = Self::member(path, &key);
            fields
                .check(self.schema.layout(), &key, start..end)
                .map_err(|e| e.at(&field))?;
            self.expect(":").map_err(|e| e.at(&field))?;
            if self.cursor_after_trivia() {
                self.expected = Some(Expected::Value(field.clone()));
            }
            self.require_value(start..end).map_err(|e| e.at(&field))?;
            if SYNTAX {
                // Capture before descending so the value offsets stay sorted.
                self.syntax.keys.push((self.at, start..end));
            }
            let val = self.value(&field, depth + 1)?;
            // A quoted key is also a valid string until its colon appears.
            if val.is_string() && self.rest().trim_start().starts_with(':') {
                return Err(Error::new(start..end, "expected a value after ':'").at(&field));
            }
            if aliases.contains(&key.as_str()) {
                return Err(Error::new(start..end, "duplicate positional field").at(&field));
            }
            insert(map, &key, val, start..end).map_err(|e| e.at(&field))?;
            self.separator()?;
        }
        Ok(())
    }

    fn value(&mut self, path: &str, depth: usize) -> Result<Value, Error> {
        self.read_value(path, depth).map_err(|e| e.at(path))
    }

    fn read_value(&mut self, path: &str, depth: usize) -> Result<Value, Error> {
        if depth > 64 {
            return Err(self.error("data nested more than 64 levels"));
        }
        self.trivia();
        let start = self.at;
        if self.at_cursor() {
            self.expected = Some(Expected::Value(path.into()));
        }
        let data = match self.rest().as_bytes().first() {
            Some(b'{') => Value::Object(self.object(path, depth, Fields::Data)?),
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
            Some(b'>') if self.rest().starts_with(">\"\"\"") => Value::String(self.string()?),
            Some(b'"') => Value::String(self.string()?),
            Some(b'-' | b'0'..=b'9') => {
                let end = self
                    .rest()
                    .find(|ch: char| !matches!(ch, '0'..='9' | '-' | '+' | '.' | 'e' | 'E'))
                    .unwrap_or(self.rest().len());
                let number = serde_json::from_str(&self.rest()[..end])
                    .map_err(|e| self.error("invalid number").with_source(e))?;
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

// Check metadata as its keys are read, while their source ranges are known.
#[derive(Clone, Copy)]
enum Fields {
    Data,
    Node,
    Edge { named: bool },
    Declaration(&'static Declaration),
}

impl Fields {
    // Validation and completion must agree about keys supplied by syntax.
    fn reserved(self, s: &SchemaInfo) -> impl Iterator<Item = &'static str> {
        let mut aliases = [].as_slice();
        let mut variants = [].as_slice();
        let names = match self {
            Self::Data => [None; 3],
            Self::Node => {
                if s.action.is_none() {
                    variants = s.kinds;
                }
                [Some(s.id), s.requires, s.action]
            }
            Self::Edge { named } => [Some(s.from), Some(s.to), s.port.filter(|_| named)],
            Self::Declaration(fields) => {
                aliases = fields.aliases;
                [Some(fields.ty), Some(fields.required), Some(fields.default)]
            }
        };
        names
            .into_iter()
            .flatten()
            .chain(aliases.iter().copied())
            .chain(variants.iter().map(|k| k.field))
    }

    fn check(self, s: &SchemaInfo, key: &str, span: Range<usize>) -> Result<(), Error> {
        if matches!(self, Self::Data) || !self.reserved(s).any(|k| k == key) {
            return Ok(());
        }
        let message = match self {
            Self::Node if Some(key) == s.requires => "use requires node.port before with".into(),
            Self::Node if s.action.is_none() && key != s.id => {
                "node metadata cannot change its kind".into()
            }
            Self::Declaration(_) => format!("'{key}' belongs in the field declaration"),
            _ => format!("duplicate field '{key}'"),
        };
        Err(Error::new(span, message))
    }
}

fn insert(map: &mut Object, key: &str, value: Value, span: Range<usize>) -> Result<(), Error> {
    if map.insert(key.into(), value).is_some() {
        return Err(Error::new(span, format!("duplicate field '{key}'")));
    }
    Ok(())
}
