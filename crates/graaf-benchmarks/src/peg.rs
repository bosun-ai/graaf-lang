//! Experimental Pest front end for the same graph document consumed by Serde.
use crate::{
    Error,
    de::{Document, Edge, Node},
};
use graaf_schema::{EdgeVariant, Payload, SchemaInfo, is_identifier};
use pest::{Parser as _, error::InputLocation, iterators::Pair};
use std::ops::Range;

mod data;

#[derive(pest_derive::Parser)]
#[grammar = "src/graaf.pest"]
struct Graaf;

type Token<'s> = Pair<'s, Rule>;

fn span(token: &Token<'_>) -> Range<usize> {
    let pos = token.as_span();
    pos.start()..pos.end()
}

pub(super) fn parse<'s>(
    source: &'s str,
    schema: &'static SchemaInfo,
) -> Result<Document<'s>, Error> {
    let mut tokens = Graaf::parse(Rule::document, source).map_err(|error| {
        let range = match error.location {
            InputLocation::Pos(pos) => pos..pos,
            InputLocation::Span((start, end)) => start..end,
        };
        Error::caused_by(range, error)
    })?;
    let ty = tokens.next().expect("graph type");
    if ty.as_str() != schema.name {
        return Err(Error::new(
            span(&ty),
            format!("expected graph type '{}'", schema.name),
        ));
    }
    let mut doc = Document::default();
    while let Some(first) = tokens.next() {
        let (name, body, explicit) = match first.as_rule() {
            Rule::EOI => break,
            Rule::explicit => {
                let mut node = first.into_inner();
                (node.next().expect("id"), node.next().expect("action"), true)
            }
            _ => (first, tokens.next().expect("declaration"), false),
        };
        let id = name.as_str();
        match body.as_rule() {
            Rule::chain => connections(schema, id, body, &mut doc.edges)?,
            Rule::declarations => {
                let map = schema.fields.resolve(id).ok_or_else(|| {
                    Error::new(span(&name), format!("expected ':' after field '{id}'")).at(id)
                })?;
                let entries =
                    data::declarations(body, map.declaration).map_err(|e| e.under(map.output))?;
                data::insert(&mut doc.fields, &name, map.input.into(), entries)?;
            }
            _ if !explicit && id == "entry" && schema.entry.is_some() => {
                let key = schema.entry.unwrap_or("entry");
                if !is_identifier(body.as_str()) {
                    return Err(Error::new(span(&body), "expected an entry id").at(key));
                }
                if doc.entry.replace(body.as_str()).is_some() {
                    return Err(Error::new(span(&name), "duplicate entry").at(key));
                }
            }
            Rule::action => {
                let step = node(schema, id, body)
                    .map_err(|e| e.under(&format!("{}[{}]", schema.nodes, doc.nodes.len())))?;
                doc.nodes.push(step);
            }
            _ => {
                if id == schema.nodes || id == schema.edges || Some(id) == schema.entry {
                    return Err(Error::new(span(&name), "reserved graph field").at(id));
                }
                let input = schema.fields.resolve(id).map_or(id, |map| map.input);
                let field = data::value(body, 0).map_err(|e| e.under(id))?;
                data::insert(&mut doc.fields, &name, input.into(), field)?;
            }
        }
    }
    Ok(doc)
}

fn edge_kind(
    schema: &'static SchemaInfo,
    token: &Token<'_>,
) -> Result<&'static EdgeVariant, Error> {
    let vocabulary = match token.as_rule() {
        Rule::id => "outcome",
        Rule::dotted => "port",
        _ => "edge kind",
    };
    schema
        .ports
        .iter()
        .find(|p| p.name == token.as_str())
        .ok_or_else(|| {
            Error::new(
                span(token),
                format!("unknown {vocabulary} '{}'", token.as_str()),
            )
        })
}

fn node<'s>(
    schema: &'static SchemaInfo,
    id: &'s str,
    action: Token<'s>,
) -> Result<Node<'s>, Error> {
    let mut parts = action.into_inner().peekable();
    let tag = parts.next().expect("node kind");
    let kind = schema
        .kinds
        .iter()
        .find(|k| k.name == tag.as_str())
        .ok_or_else(|| Error::new(span(&tag), format!("unknown node kind '{}'", tag.as_str())))?;
    let payload = parts
        .next_if(|p| p.as_rule() == Rule::payload)
        .map(|p| data::value(p.into_inner().next().expect("payload"), 0))
        .transpose()
        .map_err(|e| e.under(kind.field))?;
    if kind.unit == payload.is_some() || (kind.unit && schema.action.is_none()) {
        return Err(Error::new(span(&tag), "incompatible node payload").at(kind.field));
    }
    let requirement = if let Some(req) = parts.next_if(|p| p.as_rule() == Rule::requirement) {
        let key = schema
            .requires
            .ok_or_else(|| Error::new(span(&req), "requirements unavailable"))?;
        let mut pair = req.into_inner();
        let producer = pair.next().expect("producer").as_str();
        let outcome = edge_kind(schema, &pair.next().expect("outcome")).map_err(|e| e.at(key))?;
        Some(Box::new(serde_json::Value::String(format!(
            "{producer}.{}",
            outcome.name
        ))))
    } else {
        None
    };
    let fields = parts
        .next()
        .map(|p| data::record(p, 0))
        .transpose()?
        .unwrap_or_default();
    for field in fields.keys() {
        if field == schema.id
            || Some(field.as_str()) == schema.action
            || Some(field.as_str()) == schema.requires
            || (schema.action.is_none() && schema.kinds.iter().any(|k| k.field == field))
        {
            return Err(Error::new(span(&tag), "reserved node field").at(field));
        }
    }
    Ok(Node {
        id,
        kind,
        payload,
        requirement,
        metadata: (!fields.is_empty()).then(|| Box::new(fields)),
    })
}

fn connections<'s>(
    schema: &'static SchemaInfo,
    mut from: &'s str,
    chain: Token<'s>,
    edges: &mut Vec<Edge<'s>>,
) -> Result<(), Error> {
    let mut tokens = chain.into_inner().peekable();
    while let Some(first) = tokens.next() {
        let path = || {
            format!(
                "{}[{}].{}",
                schema.edges,
                edges.len(),
                schema.port.unwrap_or("port")
            )
        };
        let (kind, payload, target) = if matches!(first.as_rule(), Rule::port | Rule::dotted) {
            let kind = edge_kind(schema, &first).map_err(|e| e.at(&path()))?;
            if first.as_rule() == Rule::dotted && !kind.supports_dot() {
                return Err(
                    Error::new(span(&first), "write the edge kind on the arrow").at(&path())
                );
            }
            let payload = tokens.next_if(|p| p.as_rule() == Rule::payload);
            let shape = match &payload {
                None => Payload::Unit,
                Some(token) if token.as_str().starts_with('(') => Payload::Newtype,
                Some(_) => Payload::Record,
            };
            if shape != kind.payload {
                return Err(Error::new(span(&first), "incompatible edge payload").at(&path()));
            }
            let value = payload
                .map(|token| data::value(token.into_inner().next().expect("payload"), 0))
                .transpose()
                .map_err(|e| e.under(kind.field).under(&path()))?;
            (Some(kind), value, tokens.next().expect("edge target"))
        } else {
            if schema.kind_required {
                return Err(Error::new(span(&first), "expected a named edge").at(&path()));
            }
            (None, None, first)
        };
        let to = target.as_str();
        let metadata = tokens
            .next_if(|p| p.as_rule() == Rule::record)
            .map(|p| data::record(p, 0).map(Box::new))
            .transpose()
            .map_err(|e| e.under(&format!("{}[{}]", schema.edges, edges.len())))?;
        if let Some(fields) = &metadata {
            for field in [Some(schema.from), Some(schema.to), kind.and(schema.port)]
                .into_iter()
                .flatten()
            {
                if fields.contains_key(field) {
                    return Err(
                        Error::new(span(&target), "duplicate edge field").at(&format!(
                            "{}[{}].{field}",
                            schema.edges,
                            edges.len()
                        )),
                    );
                }
            }
        }
        edges.push(Edge {
            from,
            to,
            port: kind,
            payload: payload.map(Box::new),
            metadata,
        });
        from = to;
    }
    Ok(())
}
