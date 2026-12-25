use crate::arrivals::Arrivals;
use graaf_schema::{GraphSchema, Node, Outcomes, Requirement, Violation};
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
    check_outcomes(graph, &outcomes)?;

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
                Violation::at(path(targets[0]), format!("unknown port '{}'", fact.port()))
            })?;
        if port.route_only {
            return Err(Violation::at(
                path(targets[0]),
                format!(
                    "'{}' only selects a route. Require a node result instead.",
                    port.name
                ),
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

fn check_outcomes<G: GraphSchema>(graph: &G, outcomes: &[Outcomes]) -> Result<(), Violation> {
    let schema = G::SCHEMA;
    if outcomes.len() != graph.edges().len() {
        return Err(Violation::at(
            schema.edges,
            "expected one outcome set per edge",
        ));
    }
    for (i, outcome) in outcomes.iter().enumerate() {
        let names = match outcome {
            Outcomes::Unknown => continue,
            Outcomes::One(name) => std::slice::from_ref(name),
            Outcomes::AnyOf(names) => *names,
        };
        for name in names {
            if !schema
                .ports
                .iter()
                .any(|port| !port.route_only && port.name == *name)
            {
                return Err(Violation::at(
                    format!("{}[{i}]", schema.edges),
                    format!("unknown outcome '{name}'"),
                ));
            }
        }
    }
    Ok(())
}
