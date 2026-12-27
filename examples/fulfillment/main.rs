//! A caller can enforce a rule even if the input declares none.
mod schema;
use graaf::{Analyze, Claim, Verdict};
use schema::Order;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = include_str!("order.graaf");
    let policy = graaf::Requirement::new("stock", "reserved")?;
    let claim = Claim::Arrival {
        at: "ship",
        requires: &policy,
    };
    let graph = graaf::from_str::<Order>(source)?;
    assert!(matches!(graph.analysis().prove(claim)?, Verdict::Proven(_)));

    let changed = source
        .replace(" requires [payment.authorized, stock.reserved]", "")
        .replace("-documents->", "-authorized->");
    let (graph, spans) = graaf::from_str_with_spans::<Order>(&changed)?;
    if let Verdict::Counterexample(trace) = graph.analysis().prove(claim)? {
        for edge in trace.path.edge_spans::<Order>(&spans)? {
            println!("bypass: {}", &changed[edge]);
        }
    }
    Ok(())
}
