//! The reference for the checkpoint example in each package README.
//! Run with `cargo test -p graaf-packages --features catalog --lib checkpoint -- --nocapture`.

use super::Dag;
use graaf::{Analyze, Claim, Document, Verdict};

#[test]
fn checkpoint() -> Result<(), Box<dyn std::error::Error>> {
    let source = "Dag {
    entry: start
    start: Node
    review: Node
    ship: Node
    start -> review -> ship
    start -> ship
}";
    let doc = Document::<Dag>::parse("release.graaf", source)?;
    let claim = Claim::Checkpoint {
        from: "start",
        through: "review",
        to: "ship",
    };
    let Verdict::Counterexample(trace) = doc.checked().analysis().prove(claim)? else {
        panic!("the shortcut skips review");
    };
    let spans = trace.path.edge_spans::<Dag>(doc.locations())?;
    let shortcut = &doc.source()[spans[0].clone()];
    assert_eq!(shortcut, "start -> ship");
    println!("{shortcut}");

    let mut edit = doc.edit();
    edit.disconnect(&doc.edge(2)?)?;
    let fixed = edit.apply()?;
    let verdict = fixed.checked().analysis().prove(claim)?;
    assert!(matches!(verdict, Verdict::Proven(_)));
    println!("proven");
    Ok(())
}
