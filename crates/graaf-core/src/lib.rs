//! Typed graph construction with compact, ordered outgoing adjacency.
use graaf_schema::{Edge, GraphSchema, Node};
use std::collections::{HashMap, HashSet};
use std::fmt;

/// A failed property, with the Serde path of its witness.
#[derive(Debug, PartialEq, Eq)]
pub struct Violation {
    pub path: String,
    pub message: String,
}

impl Violation {
    fn at(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

impl std::error::Error for Violation {}

#[derive(Debug, Clone, Copy, Default)]
struct Arc {
    target: u32,
    edge: u32,
}

/// A document and a compact adjacency index checked together at construction.
/// Editing requires consuming this wrapper and checking the new value.
#[derive(Debug)]
pub struct Checked<G> {
    graph: G,
    offsets: Box<[u32]>,
    arcs: Box<[Arc]>,
}

fn index(i: usize) -> Result<u32, Violation> {
    u32::try_from(i).map_err(|_| Violation::at("", "graph exceeds the 32-bit index space"))
}

impl<G: GraphSchema> Checked<G> {
    /// Resolve IDs, enforce the type's rules, and retain ordered adjacency.
    ///
    /// # Errors
    /// Returns the first duplicate ID, missing endpoint or violated rule.
    pub fn new(graph: G) -> Result<Self, Violation> {
        let schema = G::SCHEMA;
        let nodes = graph.nodes();
        let edges = graph.edges();
        index(nodes.len())?;
        index(edges.len())?;
        let mut ids = HashMap::with_capacity(nodes.len());
        for (i, node) in nodes.iter().enumerate() {
            if ids.insert(node.id(), index(i)?).is_some() {
                return Err(Violation::at(
                    format!("{}[{i}].{}", schema.nodes, schema.id),
                    format!("duplicate node '{}'", node.id()),
                ));
            }
        }
        let entry = graph
            .entry()
            .map(|name| {
                ids.get(name).copied().ok_or_else(|| {
                    Violation::at(
                        schema.entry.unwrap_or("entry"),
                        format!("unknown entry '{name}'"),
                    )
                })
            })
            .transpose()?;
        let mut offsets = vec![0_u32; nodes.len() + 1];
        let mut resolved = Vec::with_capacity(edges.len());
        let mut seen = HashSet::new();
        for (i, edge) in edges.iter().enumerate() {
            let resolve = |name: &str, field| {
                ids.get(name).copied().ok_or_else(|| {
                    Violation::at(
                        format!("{}[{i}].{field}", schema.edges),
                        format!("unknown node '{name}'"),
                    )
                })
            };
            let from = resolve(edge.source_id(), schema.from)?;
            let to = resolve(edge.target_id(), schema.to)?;
            if schema.rules.unique_edges && !seen.insert((from, to)) {
                return Err(Violation::at(
                    format!("{}[{i}].{}", schema.edges, schema.to),
                    format!(
                        "duplicate edge '{} -> {}'",
                        edge.source_id(),
                        edge.target_id()
                    ),
                ));
            }
            offsets[from as usize + 1] += 1;
            resolved.push((from, to));
        }
        drop(ids);
        drop(seen);
        for i in 1..offsets.len() {
            offsets[i] += offsets[i - 1];
        }
        // Fill backwards using the end offsets as cursors. This preserves order
        // without allocating a separate cursor for every vertex.
        let mut arcs = vec![Arc::default(); edges.len()];
        for (i, (from, target)) in resolved.into_iter().enumerate().rev() {
            let cursor = &mut offsets[from as usize + 1];
            *cursor -= 1;
            arcs[*cursor as usize] = Arc {
                target,
                edge: index(i)?,
            };
        }
        offsets.rotate_left(1);
        offsets[nodes.len()] = index(edges.len())?;
        let checked = Self {
            graph,
            offsets: offsets.into_boxed_slice(),
            arcs: arcs.into_boxed_slice(),
        };
        if schema.rules.reachable {
            let root =
                entry.ok_or_else(|| Violation::at("entry", "reachability requires an entry"))?;
            checked.check_reachability(root)?;
        }
        if schema.rules.acyclic {
            checked.check_cycles()?;
        }
        Ok(checked)
    }

    /// Borrow the typed data without giving up the proof.
    pub fn graph(&self) -> &G {
        &self.graph
    }

    /// Discard the checked index and recover the original value.
    pub fn into_inner(self) -> G {
        self.graph
    }

    fn arcs_from(&self, source: usize) -> &[Arc] {
        let Some([start, end]) = self
            .offsets
            .get(source..)
            .and_then(|tail| tail.first_chunk::<2>())
        else {
            return &[];
        };
        &self.arcs[*start as usize..*end as usize]
    }

    /// Iterate over dense target indices and borrowed edge weights in document
    /// order. An unknown source has no outgoing edges.
    pub fn outgoing(&self, source: usize) -> impl ExactSizeIterator<Item = (usize, &G::Edge)> {
        self.arcs_from(source)
            .iter()
            .map(|arc| (arc.target as usize, &self.graph.edges()[arc.edge as usize]))
    }

    fn check_reachability(&self, root: u32) -> Result<(), Violation> {
        let mut reached = vec![false; self.graph.nodes().len()];
        let mut stack = vec![root];
        reached[root as usize] = true;
        while let Some(node) = stack.pop() {
            for arc in self.arcs_from(node as usize) {
                if !std::mem::replace(&mut reached[arc.target as usize], true) {
                    stack.push(arc.target);
                }
            }
        }
        if let Some(i) = reached.iter().position(|&visited| !visited) {
            let schema = G::SCHEMA;
            return Err(Violation::at(
                format!("{}[{i}].{}", schema.nodes, schema.id),
                format!("unreachable node '{}'", self.graph.nodes()[i].id()),
            ));
        }
        Ok(())
    }

    // Iterative DFS locates the actual back edge even on a very deep chain.
    fn check_cycles(&self) -> Result<(), Violation> {
        #[derive(Clone, Copy, PartialEq)]
        enum State {
            New,
            Active,
            Done,
        }
        let mut state = vec![State::New; self.graph.nodes().len()];
        let mut stack = Vec::new();
        for start in 0..state.len() {
            if state[start] != State::New {
                continue;
            }
            state[start] = State::Active;
            stack.push((start, self.arcs_from(start).iter()));
            while let Some((node, edges)) = stack.last_mut() {
                let Some(arc) = edges.next() else {
                    state[*node] = State::Done;
                    stack.pop();
                    continue;
                };
                let target = arc.target as usize;
                match state[target] {
                    State::Done => {}
                    State::New => {
                        state[target] = State::Active;
                        stack.push((target, self.arcs_from(target).iter()));
                    }
                    State::Active => {
                        let schema = G::SCHEMA;
                        return Err(Violation::at(
                            format!("{}[{}].{}", schema.edges, arc.edge, schema.to),
                            format!("cycle returns to '{}'", self.graph.nodes()[target].id()),
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(feature = "petgraph")]
impl<G: GraphSchema> Checked<G> {
    /// Borrow node and edge payloads, retaining isolated nodes, self-loops and
    /// parallel edges. Use [`Self::outgoing`] for source order.
    pub fn to_petgraph(&self) -> petgraph::graph::DiGraph<&G::Node, &G::Edge> {
        let nodes = self.graph.nodes();
        let mut graph = petgraph::graph::DiGraph::with_capacity(nodes.len(), self.arcs.len());
        for node in nodes {
            graph.add_node(node);
        }
        for source in 0..nodes.len() {
            for (target, edge) in self.outgoing(source) {
                graph.add_edge(
                    petgraph::graph::NodeIndex::new(source),
                    petgraph::graph::NodeIndex::new(target),
                    edge,
                );
            }
        }
        graph
    }
}
