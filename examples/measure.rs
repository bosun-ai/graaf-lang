//! Repeatable smoke measurement for an ordered chain. Run with --release.
use graaf::{Edge, GraphSchema, Node, NodeKind};
use serde::Deserialize;
use std::{fmt::Write as _, hint::black_box, time::Instant};

#[derive(GraphSchema, Deserialize)]
#[graaf(require(reachable, acyclic))]
struct Chain {
    #[graaf(entry)]
    first: String,
    #[graaf(nodes)]
    nodes: Vec<Vertex>,
    #[graaf(edges)]
    edges: Vec<Link>,
}

#[derive(Node, Deserialize)]
struct Vertex {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    category: Category,
}

#[derive(NodeKind, Deserialize)]
enum Category {
    Stop,
}

#[derive(Edge, Deserialize)]
struct Link {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
}

fn time<T>(rounds: u32, mut run: impl FnMut() -> T) -> std::time::Duration {
    black_box(run());
    let start = Instant::now();
    for _ in 0..rounds {
        black_box(run());
    }
    start.elapsed() / rounds
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let count: usize = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "10000".into())
        .parse()?;
    let rounds: u32 = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "10".into())
        .parse()?;
    if count == 0 || rounds == 0 {
        return Err("provide a positive node count and iteration count".into());
    }
    let mut source = String::from("Chain { entry: v0\n");
    for id in 0..count {
        writeln!(source, "v{id}: Stop")?;
        if id > 0 {
            writeln!(source, "v{} -> v{id}", id - 1)?;
        }
    }
    source.push('}');
    let checked = graaf::from_str::<Chain>(&source)?;
    assert_eq!(checked.graph().nodes.len(), count);
    assert!(matches!(checked.graph().nodes[0].category, Category::Stop));
    let parse = time(rounds, || {
        graaf::from_str::<Chain>(black_box(&source)).unwrap()
    });
    let mapped = time(rounds, || {
        graaf::from_str_with_spans::<Chain>(black_box(&source)).unwrap()
    });
    let traverse = time(rounds, || {
        let mut current = 0;
        while let Some((next, _)) = checked.outgoing(current).next() {
            current = next;
        }
        assert_eq!(current, count - 1);
    });
    println!(
        "{count} vertices, {} input bytes, mean of {rounds} iterations",
        source.len()
    );
    println!("{} adjacency bytes", checked.index_bytes());
    println!("parse and check {parse:?}, with locations {mapped:?}, follow path {traverse:?}");
    Ok(())
}
