use crate::arrivals::Arrivals;
use graaf_schema::Segment;
use graaf_schema::Segment::{Field, Index};
use graaf_schema::{Edge, EdgeRole, GraphSchema, Node, Outcomes, Requirement, Violation};
use std::collections::{BTreeMap, HashMap};

/// Check every `requires` clause against the host's outcome model.
///
/// Resolve all endpoints first. `ids` maps node IDs to zero-based positions.
/// For each source position, `outgoing` supplies pairs of target node and
/// original edge positions in declaration order. The entry and all positions
/// must refer to this graph.
///
/// # Examples
///
/// ```
/// use graaf_schema::{GraphSchema, Violation};
/// use std::collections::HashMap;
///
/// fn check_routes<G: GraphSchema>(
///     graph: &G,
///     ids: &HashMap<&str, u32>,
///     outgoing: &[Vec<(u32, u32)>],
/// ) -> Result<(), Violation> {
///     let entry = graph.entry().and_then(|name| ids.get(name).copied());
///     graaf_contracts::check(graph, entry, ids, |i| outgoing[i as usize].iter().copied())
/// }
/// ```
///
/// # Errors
///
/// Return a [`Violation`] for an unresolved requirement, a missing entry
/// when requirements exist, an invalid outcome model or an unreachable
/// target with a requirement. A path that breaks a requirement is available
/// through [`Violation::route`].
///
/// # Panics
///
/// Can panic if the ID table, entry or outgoing edge positions disagree
/// with the graph.
pub fn check<G, I>(
    graph: &G,
    entry: Option<u32>,
    ids: &HashMap<&str, u32, impl std::hash::BuildHasher>,
    outgoing: impl Fn(u32) -> I,
) -> Result<(), Violation>
where
    G: GraphSchema,
    I: Iterator<Item = (u32, u32)>,
{
    let schema = G::SCHEMA;
    let field = schema.requires.unwrap_or("requires");
    let path = |(i, slot): (usize, Option<usize>)| {
        let base = Segment::path(&[Field(schema.nodes), Index(i), Field(field)]);
        match slot {
            None => base,
            Some(j) => format!("{base}[{j}]"),
        }
    };
    let mut groups = BTreeMap::<&Requirement, Vec<_>>::new();
    for (i, node) in graph.nodes().iter().enumerate() {
        let facts = node.requirements();
        for (j, fact) in facts.iter().enumerate() {
            groups
                .entry(fact)
                .or_default()
                .push((i, (facts.len() > 1).then_some(j)));
        }
    }
    if groups.is_empty() {
        return Ok(());
    }

    let root = entry.ok_or_else(|| {
        Violation::at(
            Segment::path(&[Field(schema.entry.unwrap_or("entry"))]),
            "requirements need an entry",
        )
    })?;
    let outcomes = graph.outcomes()?;
    check_outcomes(graph, &outcomes, |key| ids.get(key).copied())?;

    // Independent facts do not require a product of all combinations. Keep
    // just one search in memory, sharing its result among all identical uses.
    for (fact, targets) in groups {
        let producer = resolve_fact(graph, fact, ids.get(fact.node()).copied(), || {
            path(targets[0])
        })?;
        let arrivals = Arrivals::from_entry(
            graph.nodes().len(),
            root,
            producer,
            fact.port(),
            &outcomes,
            &outgoing,
        );
        for (target, slot) in targets {
            let name = graph.nodes()[target].id();
            if let Some(route) = arrivals.route(target, false) {
                let description = route.describe(graph);
                return Err(Violation::at(
                    path((target, slot)),
                    format!("{name} requires {fact}\n  {description}"),
                )
                .with_route(route.edges()));
            }
            if !arrivals.reached(target) {
                return Err(Violation::at(
                    path((target, slot)),
                    format!("unreachable node '{name}' requires {fact}"),
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn resolve_fact<G: GraphSchema>(
    graph: &G,
    fact: &Requirement,
    producer: Option<u32>,
    path: impl Fn() -> String,
) -> Result<u32, Violation> {
    let producer =
        producer.ok_or_else(|| Violation::at(path(), format!("unknown node '{}'", fact.node())))?;
    let port = G::SCHEMA
        .ports
        .iter()
        .find(|port| port.name == fact.port())
        .ok_or_else(|| Violation::at(path(), format!("unknown outcome '{}'", fact.port())))?;
    if port.role != EdgeRole::Outcome
        || !port.accepts_source(graph.nodes()[producer as usize].kind_name())
    {
        return Err(Violation::at(
            path(),
            format!("'{}' is not a result of '{}'", port.name, fact.node()),
        ));
    }
    Ok(producer)
}

pub(super) fn check_outcomes<G: GraphSchema>(
    graph: &G,
    outcomes: &[Outcomes],
    id: impl Fn(&str) -> Option<u32>,
) -> Result<(), Violation> {
    let schema = G::SCHEMA;
    if outcomes.len() != graph.edges().len() {
        return Err(Violation::at(
            Segment::path(&[Field(schema.edges)]),
            "expected one outcome set per edge",
        ));
    }
    for (i, outcome) in outcomes.iter().enumerate() {
        let edge = &graph.edges()[i];
        if edge
            .variant()
            .is_some_and(|kind| kind.role == EdgeRole::Relation)
            && !matches!(outcome, Outcomes::AnyOf([]))
        {
            return Err(Violation::at(
                Segment::path(&[Field(schema.edges), Index(i)]),
                "a structural relationship cannot be an execution route",
            ));
        }
        let names = match outcome {
            Outcomes::Unknown => continue,
            Outcomes::One(name) => std::slice::from_ref(name),
            Outcomes::AnyOf(names) => *names,
        };
        for name in names {
            if !schema.ports.iter().any(|port| {
                port.role == EdgeRole::Outcome
                    && port.name == *name
                    && (port.from.is_empty()
                        || port.accepts_source(
                            graph.nodes()[id(edge.source_id()).expect("checked endpoint") as usize]
                                .kind_name(),
                        ))
            }) {
                return Err(Violation::at(
                    Segment::path(&[Field(schema.edges), Index(i)]),
                    format!("unknown outcome '{name}'"),
                ));
            }
        }
    }
    Ok(())
}
