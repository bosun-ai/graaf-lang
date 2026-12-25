use std::fmt::Write as _;

/// Deterministic inputs shared by Criterion and the separate heap profiler.
#[must_use]
pub fn workloads() -> [(&'static str, String); 5] {
    [
        (
            "release",
            include_str!("../../../examples/release/release.graaf").into(),
        ),
        ("chain-100", chain(100)),
        ("chain-10000", chain(10_000)),
        ("branches-1000", branches(1_000)),
        ("block-64k", block()),
    ]
}

fn chain(nodes: usize) -> String {
    let mut source = String::from("Release {\n    entry: v0\n    v0: Check\n");
    for i in 1..nodes {
        writeln!(source, "    v{i}: Check\n    v{} -> v{i}", i - 1).unwrap();
    }
    source.push('}');
    source
}

fn branches(count: usize) -> String {
    let mut source = String::from("Release {\n    entry: review\n    review: Check\n");
    for i in 0..count {
        writeln!(source, "    p{i}: Run(\"ship {i}\") requires review.pass with {{ label: \"Publish {i}\" }}\n    review.pass -> p{i}").unwrap();
    }
    source.push('}');
    source
}

fn block() -> String {
    let mut source = String::from("Release {\n    entry: explain\n    explain: Run(\"\"\"\n");
    for i in 0..1024 {
        writeln!(
            source,
            "        Inspect file {i:04} and explain its role in this release."
        )
        .unwrap();
    }
    source.push_str("        \"\"\")\n}");
    source
}
