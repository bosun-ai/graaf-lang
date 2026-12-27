//! Compare a policy against the same revisions a reviewer sees.
#[path = "fulfillment/schema.rs"]
mod schema;
use graaf::{Claim, Requirement, diff::compare, from_str};
use schema::Order;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let text = include_str!("fulfillment/order.graaf");
    let proposal = text
        .replace(" requires [payment.authorized, stock.reserved]", "")
        .replace("-documents->", "-authorized->");
    let before = from_str::<Order>(text)?;
    let after = from_str::<Order>(&proposal)?;
    let reserved = Requirement::new("stock", "reserved")?;
    let claim = Claim::Arrival {
        at: "ship",
        requires: &reserved,
    };
    let report = compare(&before, &after, &[], &[claim])?;
    println!("{report}");
    Ok(())
}
