use graaf_schema::{Edge, GraphSchema, Node, Violation};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Arc {
    pub(super) target: u32,
    pub(super) edge: u32,
}

#[derive(Debug)]
pub(super) struct Adjacency {
    offsets: Box<[u32]>,
    arcs: Box<[Arc]>,
}

pub(super) fn index(i: usize) -> Result<u32, Violation> {
    u32::try_from(i).map_err(|_| Violation::at("$", "graph exceeds the 32-bit index space"))
}

impl Adjacency {
    pub(super) fn resolve<G: GraphSchema>(graph: &G) -> Result<(Self, Option<u32>), Violation> {
        let schema = G::SCHEMA;
        let nodes = graph.nodes();
        let edges = graph.edges();
        index(nodes.len())?;
        index(edges.len())?;
        let mut ids = HashMap::with_capacity(nodes.len());
        let mut has_requirements = false;
        for (i, node) in nodes.iter().enumerate() {
            has_requirements |= node.requirement().is_some();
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
            let source = &nodes[from as usize];
            let target = &nodes[to as usize];
            if let Some(field) = schema.port {
                if let Some(kind) = edge.variant() {
                    kind.check(source.kind_name(), target.kind_name(), field)
                        .map_err(|why| why.under(format!("{}[{i}]", schema.edges)))?;
                } else if edge.missing_kind() {
                    return Err(Violation::at(
                        format!("{}[{i}].{field}", schema.edges),
                        "expected an edge kind",
                    ));
                }
            }
            G::check_edge(i, source, edge, target)?;
            offsets[from as usize + 1] += 1;
            resolved.push((from, to));
        }
        // Release the lookup table before allocating arcs on graphs without contracts.
        let contract_ids = has_requirements.then_some(ids);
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
        let adjacency = Self {
            offsets: offsets.into_boxed_slice(),
            arcs: arcs.into_boxed_slice(),
        };
        if let Some(ids) = contract_ids {
            graaf_contracts::check(graph, entry, &ids, |node| {
                adjacency
                    .arcs_from(node as usize)
                    .iter()
                    .map(|arc| (arc.target, arc.edge))
            })?;
        }
        Ok((adjacency, entry))
    }

    pub(super) fn arcs_from(&self, source: usize) -> &[Arc] {
        let Some([start, end]) = self
            .offsets
            .get(source..)
            .and_then(|tail| tail.first_chunk::<2>())
        else {
            return &[];
        };
        &self.arcs[*start as usize..*end as usize]
    }

    pub(super) fn bytes(&self) -> usize {
        size_of_val(&*self.offsets) + size_of_val(&*self.arcs)
    }
}
