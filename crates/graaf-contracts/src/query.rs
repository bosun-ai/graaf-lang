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
    /// At least one arrival lacks the required result.
    pub absent: bool,
    /// At least one arrival has the required result.
    pub present: bool,
}

/// A zero-based edge position and the actual outcome taken on that visit.
///
/// `None` means the result is unknown. A route label can differ from the
/// result that caused the host to take it.
pub type Hop = (u32, Option<&'static str>);

/// The result for one target and one fact in a checked host model.
pub enum Arrival {
    /// The target is reachable and the fact holds on every arrival.
    Holds {
        /// One route that reaches the target with the required result.
        route: Vec<Hop>,
        /// Possible truth values of the fact at every node in declaration order.
        states: Vec<ArrivalStates>,
    },
    /// A route reaches the target without the required result.
    Violation(Vec<Hop>),
    /// No route in the outcome model reaches the target.
    Unreachable,
    /// The graph has no entry or the host cannot supply a transition model.
    Unsupported(Violation),
}

/// Check one fact on every arrival at a target node ID.
///
/// Use the same node positions and `(target, edge)` pairs as [`crate::check`].
/// The fact names the producer and its required result. The host's model
/// must include all possible outcomes, including retries and fallbacks.
///
/// # Examples
///
/// ```
/// use graaf_contracts::{Arrival, query};
/// use graaf_schema::{GraphSchema, Requirement, Violation};
/// use std::collections::HashMap;
///
/// fn check_release<G: GraphSchema>(
///     graph: &G,
///     ids: &HashMap<&str, u32>,
///     outgoing: &[Vec<(u32, u32)>],
/// ) -> Result<Arrival, Violation> {
///     let fact = Requirement::new("review", "pass")?;
///     query(graph, "ship", &fact, |id| ids.get(id).copied(), |i| {
///         outgoing[i as usize].iter().copied()
///     })
/// }
/// ```
///
/// # Errors
///
/// Return a [`Violation`] for an invalid target, an unknown fact or a
/// malformed outcome table. A missing entry or an unavailable model
/// gives [`Arrival::Unsupported`].
///
/// # Panics
///
/// Can panic if the ID lookup or outgoing edge positions are inconsistent
/// with the supplied graph.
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
