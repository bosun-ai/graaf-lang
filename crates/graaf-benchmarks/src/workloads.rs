use std::fmt::Write as _;

/// Return `(name, source)` pairs for the release, chain, branch and long string cases.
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
        writeln!(source, "    p{i}: Run(\"ship {i}\") requires review.pass with {{ label: \"Publish {i}\" }}\n    review -pass-> p{i}").unwrap();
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

/// Generate `(name, source)` pairs for code graphs of increasing size.
///
/// Each file contributes four edges. Consume one document at a time to
/// keep previous cases out of heap measurements.
pub fn code_graphs() -> impl Iterator<Item = (&'static str, String)> {
    [
        ("code-1000", 250),
        ("code-10000", 2500),
        ("code-100000", 25000),
    ]
    .into_iter()
    .map(|(name, files)| (name, code_graph(files)))
}

fn code_graph(files: usize) -> String {
    let mut text = String::from("Codebase {\nroot: Directory(\"src\")\n");
    for i in 0..files {
        let next = (i + 1) % files;
        writeln!(text, r#"f{i}: File("src/{i}.rs") s{i}: Symbol("fn_{i}")
root -contains-> f{i} -declares {{ line: 12 }}-> s{i} -uses {{ kind: "call", site_count: 2 }}-> s{next}
f{i} -references(23)-> s{next}"#).unwrap();
    }
    text.push('}');
    text
}
