use graaf_schema::Segment;
use graaf_schema::Segment::{Field, Index};
use graaf_schema::{Edge, GraphSchema, Node, NodeIssue, Rules, Violation};
use std::collections::HashMap;

use crate::{EdgeIndex, Link, NodeIndex};

#[derive(Debug)]
pub(super) struct Adjacency {
    offsets: Box<[u32]>,
    arcs: Box<[Link]>,
}

pub(super) fn index(i: usize) -> Result<u32, Violation> {
    u32::try_from(i).map_err(|_| Violation::at("$", "graph exceeds the 32-bit index space"))
}

impl Adjacency {
    pub(super) fn resolve<G: GraphSchema>(
        graph: &G,
        rules: Rules,
    ) -> Result<(Self, Option<u32>), Violation> {
        let schema = G::SCHEMA;
        let nodes = graph.nodes();
        let edges = graph.edges();
        index(nodes.len())?;
        index(edges.len())?;
        let mut ids = HashMap::with_capacity(nodes.len());
        let mut has_requirements = false;
        for (i, node) in nodes.iter().enumerate() {
            has_requirements |= !node.requirements().is_empty();
            if let Some(first) = ids.insert(node.id(), index(i)?) {
                let path =
                    |row| Segment::path(&[Field(schema.nodes), Index(row), Field(schema.id)]);
                return Err(Violation::node(path(i), NodeIssue::Duplicate, node.id())
                    .with_conflict(path(first as usize)));
            }
        }
        let entry = graph
            .entry()
            .map(|name| {
                ids.get(name).copied().ok_or_else(|| {
                    Violation::node(
                        Segment::path(&[Field(schema.entry.unwrap_or("entry"))]),
                        NodeIssue::MissingEntry,
                        name,
                    )
                })
            })
            .transpose()?;
        let mut offsets = vec![0_u32; nodes.len() + 1];
        let mut resolved = Vec::with_capacity(edges.len());
        let mut seen = HashMap::new();
        for (i, edge) in edges.iter().enumerate() {
            let resolve = |name: &str, field, issue| {
                ids.get(name).copied().ok_or_else(|| {
                    Violation::node(
                        Segment::path(&[Field(schema.edges), Index(i), Field(field)]),
                        issue,
                        name,
                    )
                })
            };
            let from = resolve(edge.source_id(), schema.from, NodeIssue::MissingSource)?;
            let to = resolve(edge.target_id(), schema.to, NodeIssue::MissingTarget)?;
            if rules.unique_edges || rules.edge_key.is_some() {
                let key = rules.edge_key.map(|_| G::edge_key(edge));
                if let Some(first) = seen.insert((from, to, key), i) {
                    return Err(duplicate::<G>(edge, i, first, rules.unique_edges));
                }
            }
            let source = &nodes[from as usize];
            let target = &nodes[to as usize];
            if let Some(field) = schema.port {
                if let Some(kind) = edge.variant() {
                    kind.check(source.kind_name(), target.kind_name(), field)
                        .map_err(|why| {
                            why.under(Segment::path(&[Field(schema.edges), Index(i)]))
                        })?;
                } else if edge.missing_kind() {
                    return Err(Violation::at(
                        Segment::path(&[Field(schema.edges), Index(i), Field(field)]),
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
        let mut arcs = vec![Link::default(); edges.len()];
        for (i, (from, target)) in resolved.into_iter().enumerate().rev() {
            let cursor = &mut offsets[from as usize + 1];
            *cursor -= 1;
            arcs[*cursor as usize] = Link {
                node: NodeIndex(target),
                edge: EdgeIndex(index(i)?),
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
                    .map(|arc| (arc.node.0, arc.edge.0))
            })?;
        }
        Ok((adjacency, entry))
    }

    pub(super) fn arcs_from(&self, source: usize) -> &[Link] {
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

fn duplicate<G: GraphSchema>(edge: &G::Edge, i: usize, first: usize, unique: bool) -> Violation {
    let schema = G::SCHEMA;
    let path = |index| {
        if unique {
            Segment::path(&[Field(schema.edges), Index(index), Field(schema.to)])
        } else {
            Segment::path(&[Field(schema.edges), Index(index)])
        }
    };
    Violation::at(
        path(i),
        format!(
            "duplicate edge '{} -> {}' (first at {})",
            edge.source_id(),
            edge.target_id(),
            path(first)
        ),
    )
    .with_conflict(path(first))
}
