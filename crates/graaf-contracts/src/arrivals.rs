use graaf_schema::{Edge, GraphSchema, Node, Outcomes};
use std::collections::VecDeque;
use std::fmt::Write;

#[derive(Clone, Copy)]
struct State {
    node: u32,
    holds: bool,
}

#[derive(Clone, Copy)]
enum Previous {
    Unseen,
    Entry,
    Via { source: State, edge: u32 },
}

/// For each node, retain one shortest witness for each possible truth value.
/// The fact is absent at entry. Visiting the producer replaces the old result
/// even after a retry. Other nodes preserve it.
pub(super) struct Arrivals<'a> {
    previous: Vec<[Previous; 2]>,
    producer: u32,
    port: &'a str,
    outcomes: &'a [Outcomes],
}

impl<'a> Arrivals<'a> {
    pub(super) fn from_entry<I: Iterator<Item = (u32, u32)>>(
        count: usize,
        entry: u32,
        producer: u32,
        port: &'a str,
        outcomes: &'a [Outcomes],
        outgoing: impl Fn(u32) -> I,
    ) -> Self {
        let mut previous = vec![[Previous::Unseen; 2]; count];
        previous[entry as usize][0] = Previous::Entry;
        let mut pending = VecDeque::from([State {
            node: entry,
            holds: false,
        }]);
        while let Some(source) = pending.pop_front() {
            for (node, edge) in outgoing(source.node) {
                let mut visit = |actual: Option<&str>| {
                    // Unknown results cannot establish an obligation.
                    let holds = if source.node == producer {
                        actual == Some(port)
                    } else {
                        source.holds
                    };
                    let prior = &mut previous[node as usize][usize::from(holds)];
                    if matches!(prior, Previous::Unseen) {
                        *prior = Previous::Via { source, edge };
                        pending.push_back(State { node, holds });
                    }
                };
                match outcomes[edge as usize] {
                    Outcomes::Unknown => visit(None),
                    Outcomes::One(name) => visit(Some(name)),
                    Outcomes::AnyOf(names) => {
                        for name in names {
                            visit(Some(name));
                        }
                    }
                }
            }
        }
        Self {
            previous,
            producer,
            port,
            outcomes,
        }
    }

    pub(super) fn reached(&self, target: usize) -> bool {
        !matches!(self.previous[target][1], Previous::Unseen)
    }

    #[cfg(feature = "proofs")]
    pub(super) fn states(&self) -> Vec<crate::ArrivalStates> {
        self.previous
            .iter()
            .map(|[no, yes]| crate::ArrivalStates {
                absent: !matches!(no, Previous::Unseen),
                present: !matches!(yes, Previous::Unseen),
            })
            .collect()
    }

    pub(super) fn route(&self, target: usize, mut holds: bool) -> Option<Route> {
        let mut prior = self.previous[target][usize::from(holds)];
        let mut hops = Vec::new();
        loop {
            match prior {
                Previous::Unseen => return None,
                Previous::Entry => {
                    hops.reverse();
                    return Some(Route { target, hops });
                }
                Previous::Via { source, edge } => {
                    let actual = match self.outcomes[edge as usize] {
                        Outcomes::Unknown => None,
                        Outcomes::One(name) => Some(name),
                        Outcomes::AnyOf(names) => names.iter().copied().find(|&name| {
                            source.node != self.producer || (name == self.port) == holds
                        }),
                    };
                    hops.push((edge, actual));
                    holds = source.holds;
                    prior = self.previous[source.node as usize][usize::from(holds)];
                }
            }
        }
    }
}

pub(super) struct Route {
    target: usize,
    pub(super) hops: Vec<(u32, Option<&'static str>)>,
}

impl Route {
    pub(super) fn edges(&self) -> Vec<u32> {
        self.hops.iter().map(|hop| hop.0).collect()
    }

    pub(super) fn describe<G: GraphSchema>(&self, graph: &G) -> String {
        let mut text = String::new();
        for &(edge, port) in &self.hops {
            let route = &graph.edges()[edge as usize];
            text.push_str(route.source_id());
            if let Some(name) = port.or_else(|| route.port())
                && (Some(name) != G::SCHEMA.default_port || route.port() != Some(name))
            {
                let _ = write!(text, " -{name}-> ");
            } else {
                text.push_str(" -> ");
            }
        }
        text.push_str(graph.nodes()[self.target].id());
        text
    }
}
