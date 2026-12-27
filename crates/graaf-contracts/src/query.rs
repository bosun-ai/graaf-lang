//! Evidence for policy checks made independently of a graph's text.
use crate::{
    arrivals::Arrivals,
    requirements::{check_outcomes, resolve_fact},
};
use graaf_schema::Segment;
use graaf_schema::Segment::Field;
use graaf_schema::{GraphSchema, Requirement, Violation};

/// The reachable truth values on arrival at one vertex. An unreachable
/// vertex has both flags clear.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArrivalStates {
    pub absent: bool,
    pub present: bool,
}

/// An original edge position and the actual outcome taken on this visit.
pub type Hop = (u32, Option<&'static str>);

/// The result for one target and one fact in a checked host model.
pub enum Arrival {
    Holds {
        route: Vec<Hop>,
        states: Vec<ArrivalStates>,
    },
    Violation(Vec<Hop>),
    Unreachable,
    Unsupported(Violation),
}

/// Query the same model as inline requirements using a checked graph's
/// resolved IDs and outgoing (destination, edge position) pairs.
///
/// # Errors
/// Returns invalid query names or a malformed outcome table. A host that
/// declines to supply a sequential model yields an unsupported decision.
///
/// # Panics
/// The adjacency and ID lookups must belong to this checked graph.
pub fn query<G: GraphSchema, I: Iterator<Item = (u32, u32)>>(
    graph: &G,
    target: &str,
    fact: &Requirement,
    id: impl Fn(&str) -> Option<u32>,
    outgoing: impl Fn(u32) -> I,
) -> Result<Arrival, Violation> {
    let target = id(target).ok_or_else(|| {
        Violation::at(
            Segment::path(&[Field(G::SCHEMA.nodes)]),
            format!("unknown node '{target}'"),
        )
    })? as usize;
    let producer = resolve_fact(graph, fact, id(fact.node()), || "requires".to_owned())?;
    let Some(entry) = graph.entry().and_then(&id) else {
        return Ok(Arrival::Unsupported(Violation::at(
            Segment::path(&[Field(G::SCHEMA.entry.unwrap_or("entry"))]),
            "arrival queries need an entry",
        )));
    };
    let outcomes = match graph.outcomes() {
        Ok(outcomes) => outcomes,
        Err(reason) => return Ok(Arrival::Unsupported(reason)),
    };
    check_outcomes(graph, &outcomes, &id)?;
    let arrivals = Arrivals::from_entry(
        graph.nodes().len(),
        entry,
        producer,
        fact.port(),
        &outcomes,
        outgoing,
    );
    if let Some(route) = arrivals.route(target, false) {
        return Ok(Arrival::Violation(route.hops));
    }
    Ok(match arrivals.route(target, true) {
        Some(route) => Arrival::Holds {
            route: route.hops,
            states: arrivals.states(),
        },
        None => Arrival::Unreachable,
    })
}
