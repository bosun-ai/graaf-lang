//! Index an owned definition without depending on a parser or graph storage.
use crate::{
    KindDefinition, NodeIssue, NodeShape, Payload, RelationDefinition, RelationShape,
    SchemaDefinition, Tag, Violation, Vocabulary, is_identifier,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn check_fields(fields: &crate::RecordFields) -> Result<(), Violation> {
    for (name, field) in fields {
        field
            .check_declaration()
            .map_err(|error| error.under(crate::Segment::path(&[crate::Segment::Key(name)])))?;
    }
    Ok(())
}

/// A checked definition and the indexes for looking up its vocabulary.
///
/// Use `CompiledSchema::try_from(definition)` for typed input. Serde runs
/// the same checks. For Graaf text, use `graaf::Schema::load`.
///
/// ```
/// use graaf_schema::{CompiledSchema, SchemaDefinition, Vocabulary};
/// let definition = SchemaDefinition {
///     name: "Library".into(), rules: Default::default(),
///     kinds: vec![], relations: vec![],
/// };
/// let schema = CompiledSchema::try_from(definition)?;
/// assert_eq!(schema.name(), "Library");
/// # Ok::<(), graaf_schema::Violation>(())
/// ```
#[derive(Debug, Serialize)]
pub struct CompiledSchema {
    #[serde(flatten)]
    definition: SchemaDefinition,
    #[serde(skip)]
    kinds: HashMap<String, usize>,
    #[serde(skip)]
    arrows: HashMap<String, Endpoints>,
}

impl<'de> Deserialize<'de> for CompiledSchema {
    fn deserialize<D: serde::Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        SchemaDefinition::from_record(decoder)?
            .try_into()
            .map_err(serde::de::Error::custom)
    }
}

/// The exact pairs of node kinds allowed for one relation name.
#[derive(Debug)]
pub struct Endpoints {
    first: usize,
    targets: HashMap<String, HashMap<String, usize>>,
}

impl Endpoints {
    /// Match each supplied endpoint against the same declaration.
    #[must_use]
    pub fn accepts(&self, source: Option<&str>, target: Option<&str>) -> bool {
        let allows =
            |choices: &HashMap<String, usize>| target.is_none_or(|to| choices.contains_key(to));
        match source {
            Some(name) => self.targets.get(name).is_some_and(allows),
            None => target.is_none() || self.targets.values().any(allows),
        }
    }
}

impl CompiledSchema {
    /// Borrow the declarations in their original order.
    #[must_use]
    pub fn definition(&self) -> &SchemaDefinition {
        &self.definition
    }

    /// Find the allowed pairs for an arrow without copying them.
    #[must_use]
    pub fn endpoints(&self, name: &str) -> Option<&Endpoints> {
        self.arrows.get(name)
    }
}

impl TryFrom<SchemaDefinition> for CompiledSchema {
    type Error = Violation;

    fn try_from(definition: SchemaDefinition) -> Result<Self, Violation> {
        if !is_identifier(&definition.name) {
            return Err(Violation::at("name", "expected a graph identifier"));
        }
        let mut kinds = HashMap::with_capacity(definition.kinds.len());
        for (i, kind) in definition.kinds.iter().enumerate() {
            if !is_identifier(&kind.name)
                || !kind.name.starts_with(|c: char| c.is_ascii_uppercase())
            {
                return Err(Violation::at(
                    format!("kinds[{i}].name"),
                    "a node kind must start with an uppercase letter",
                ));
            }
            match &kind.definition {
                NodeShape::Unit => {}
                NodeShape::Node(ty) => ty
                    .check_declaration()
                    .map_err(|error| error.under(format!("kinds[{i}].definition.Node")))?,
                NodeShape::Record(fields) => check_fields(fields)
                    .map_err(|error| error.under(format!("kinds[{i}].definition.Record")))?,
            }
            if let Some(first) = kinds.insert(kind.name.clone(), i) {
                return Err(Violation::node(
                    format!("kinds[{i}].name"),
                    NodeIssue::Duplicate,
                    &kind.name,
                )
                .with_conflict(format!("kinds[{first}].name")));
            }
        }
        let mut arrows = HashMap::new();
        for (i, relation) in definition.relations.iter().enumerate() {
            for (key, kind, issue) in [
                ("from", &relation.from, NodeIssue::MissingSource),
                ("to", &relation.to, NodeIssue::MissingTarget),
            ] {
                if !kinds.contains_key(kind) {
                    return Err(Violation::node(
                        format!("relations[{i}].{key}"),
                        issue,
                        kind,
                    ));
                }
            }
            let name = relation.name();
            let label = || format!("relations[{i}].definition.edge");
            if !is_identifier(name) {
                return Err(Violation::at(label(), "expected an edge identifier"));
            }
            if relation.value.is_some() && !relation.fields.is_empty() {
                return Err(Violation::at(
                    format!("relations[{i}].fields"),
                    "an edge can have either a value or named fields",
                ));
            }
            if let Some(ty) = &relation.value {
                ty.check_declaration()
                    .map_err(|error| error.under(format!("relations[{i}].value")))?;
            }
            check_fields(&relation.fields)
                .map_err(|error| error.under(format!("relations[{i}].fields")))?;
            let pairs = arrows.entry(name.to_owned()).or_insert_with(|| Endpoints {
                first: i,
                targets: HashMap::new(),
            });
            let first = &definition.relations[pairs.first];
            if first.value != relation.value || first.fields != relation.fields {
                return Err(
                    Violation::at(label(), format!("conflicting payloads for '{name}'"))
                        .with_conflict(format!("relations[{}].definition.edge", pairs.first)),
                );
            }
            let targets = pairs.targets.entry(relation.from.clone()).or_default();
            if let Some(previous) = targets.insert(relation.to.clone(), i) {
                return Err(Violation::at(
                    label(),
                    format!("duplicate declaration of '{name}' for these node kinds"),
                )
                .with_conflict(format!("relations[{previous}].definition.edge")));
            }
        }
        Ok(Self {
            definition,
            kinds,
            arrows,
        })
    }
}

impl Tag for KindDefinition {
    fn name(&self) -> &str {
        &self.name
    }
    fn payload(&self) -> Payload {
        match self.definition {
            NodeShape::Unit => Payload::Unit,
            NodeShape::Node(_) => Payload::Newtype,
            NodeShape::Record(_) => Payload::Record,
        }
    }
}

impl Tag for RelationDefinition {
    fn name(&self) -> &str {
        let RelationShape::Edge(name) = &self.definition;
        name
    }

    fn payload(&self) -> Payload {
        if self.value.is_some() {
            Payload::Newtype
        } else if self.fields.is_empty() {
            Payload::Unit
        } else {
            Payload::Record
        }
    }
}

impl Vocabulary for CompiledSchema {
    type Kind = KindDefinition;
    type Arrow = RelationDefinition;

    fn name(&self) -> &str {
        &self.definition.name
    }

    fn kind(&self, name: &str) -> Option<&Self::Kind> {
        Some(&self.definition.kinds[*self.kinds.get(name)?])
    }

    fn arrow(&self, name: &str) -> Option<&Self::Arrow> {
        Some(&self.definition.relations[self.arrows.get(name)?.first])
    }

    fn edge_names<'a>(
        &'a self,
        from: Option<&'a str>,
        to: Option<&'a str>,
    ) -> impl Iterator<Item = &'a str> {
        self.definition
            .relations
            .iter()
            .enumerate()
            .filter_map(move |(i, r)| {
                let pairs = &self.arrows[r.name()];
                (pairs.first == i && pairs.accepts(from, to)).then_some(r.name())
            })
    }

    fn accepts(&self, arrow: &Self::Arrow, source: Option<&str>, target: &str) -> bool {
        self.endpoints(arrow.name())
            .is_some_and(|pairs| pairs.accepts(source, Some(target)))
    }
}
