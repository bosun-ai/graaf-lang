use crate::arrivals::Arrivals;
use graaf_schema::{Edge, EdgeRole, GraphSchema, Node, Outcomes, Requirement, Violation};
use std::collections::{BTreeMap, HashMap};

/// Check requirements against the host's actual outcomes. Called by graph
/// construction after resolving every endpoint against the same node table.
/// The adjacency view supplies (target position, original edge position) pairs.
///
/// # Errors
/// A reference must resolve, and every required target must be reached only
/// with its fact established. Invalid host outcome mappings are also rejected.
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
    let path = |i| format!("{}[{i}].{field}", schema.nodes);
    let mut groups = BTreeMap::<&Requirement, Vec<usize>>::new();
    for (i, node) in graph.nodes().iter().enumerate() {
        if let Some(fact) = node.requirement() {
            groups.entry(fact).or_default().push(i);
        }
    }
    if groups.is_empty() {
        return Ok(());
    }

    let root = entry.ok_or_else(|| {
        Violation::at(
            schema.entry.unwrap_or("entry"),
            "requirements need an entry",
        )
    })?;
    let outcomes = graph.outcomes()?;
    check_outcomes(graph, &outcomes, ids)?;

    // Independent facts do not require a product of all combinations. Keep
    // just one search in memory, sharing its result among all identical uses.
    for (fact, targets) in groups {
        let producer = ids.get(fact.node()).ok_or_else(|| {
            Violation::at(path(targets[0]), format!("unknown node '{}'", fact.node()))
        })?;
        let port = schema
            .ports
            .iter()
            .find(|port| port.name == fact.port())
            .ok_or_else(|| {
                Violation::at(
                    path(targets[0]),
                    format!("unknown outcome '{}'", fact.port()),
                )
            })?;
        if port.role != EdgeRole::Outcome
            || !port.accepts_source(graph.nodes()[*producer as usize].kind_name())
        {
            return Err(Violation::at(
                path(targets[0]),
                format!("'{}' is not a result of '{}'", port.name, fact.node()),
            ));
        }
        let arrivals = Arrivals::from_entry(
            graph.nodes().len(),
            root,
            *producer,
            fact.port(),
            &outcomes,
            &outgoing,
        );
        for target in targets {
            let name = graph.nodes()[target].id();
            if let Some(route) = arrivals.failing_route(target) {
                let description = route.describe(graph);
                return Err(Violation::at(
                    path(target),
                    format!("{name} requires {fact}\n  {description}"),
                )
                .with_route(route.edges()));
            }
            if !arrivals.reached(target) {
                return Err(Violation::at(
                    path(target),
                    format!("unreachable node '{name}' requires {fact}"),
                ));
            }
        }
    }
    Ok(())
}

fn check_outcomes<G: GraphSchema>(
    graph: &G,
    outcomes: &[Outcomes],
    ids: &HashMap<&str, u32, impl std::hash::BuildHasher>,
) -> Result<(), Violation> {
    let schema = G::SCHEMA;
    if outcomes.len() != graph.edges().len() {
        return Err(Violation::at(
            schema.edges,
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
                format!("{}[{i}]", schema.edges),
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
                            graph.nodes()[ids[edge.source_id()] as usize].kind_name(),
                        ))
            }) {
                return Err(Violation::at(
                    format!("{}[{i}]", schema.edges),
                    format!("unknown outcome '{name}'"),
                ));
            }
        }
    }
    Ok(())
}
