//! Measure public graph operations independently of the parser comparison.
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use graaf::Checked;
use graaf_benchmarks::workloads;
use schema::Release;
use std::hint::black_box;

#[path = "../../../examples/codebase/schema.rs"]
mod code;
#[path = "../../../examples/release/schema.rs"]
mod schema;

fn targets<G: graaf::GraphSchema>(graph: &Checked<G>) -> usize {
    (0..graph.graph().nodes().len())
        .flat_map(|source| graph.outgoing(source))
        .map(|(target, _)| target)
        .sum()
}

fn output<G: graaf::GraphSchema + serde::Serialize>(
    group: &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>,
    name: &str,
    data: &G,
    text: &str,
) {
    group.throughput(Throughput::Bytes(text.len() as u64));
    group.bench_function(BenchmarkId::new("format", name), |b| {
        b.iter(|| graaf::to_string(black_box(data)).unwrap());
    });
    let mut bytes = Vec::new();
    graaf::to_writer(&mut bytes, data).unwrap();
    assert_eq!(bytes, text.as_bytes());
    group.bench_function(BenchmarkId::new("stream", name), |b| {
        b.iter(|| graaf::to_writer(std::io::sink(), black_box(data)).unwrap());
    });
}

#[cfg(feature = "edit")]
fn editor<G>(
    group: &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>,
    name: &str,
    source: &str,
) where
    G: graaf::GraphSchema + serde::de::DeserializeOwned + serde::Serialize,
    G::Node: serde::Serialize,
    G::Edge: serde::Serialize,
{
    group.throughput(Throughput::Bytes(source.len() as u64));
    group.bench_function(BenchmarkId::new("open", name), |b| {
        b.iter(|| graaf::Document::<G>::parse(name, black_box(source)).unwrap());
    });
    let doc = graaf::Document::<G>::parse(name, source).unwrap();
    group.bench_function(BenchmarkId::new("format-document", name), |b| {
        b.iter(|| black_box(&doc).format().unwrap());
    });
}

fn graphs(c: &mut Criterion) {
    let mut group = c.benchmark_group("graph");
    for (name, source) in workloads() {
        #[cfg(feature = "edit")]
        editor::<Release>(&mut group, name, &source);
        let checked = graaf::from_str::<Release>(&source).unwrap();
        let data = checked.graph();
        let root = data
            .steps
            .iter()
            .position(|node| node.id == data.start)
            .unwrap();
        let proof = checked.reachability_from(root).unwrap();
        assert!(proof.verify(data, root));
        assert_eq!(
            graaf::from_str_with_spans::<Release>(&source)
                .unwrap()
                .0
                .graph(),
            data
        );
        let text = graaf::to_string(data).unwrap();
        assert_eq!(graaf::from_str::<Release>(&text).unwrap().graph(), data);
        let degrees: usize = (0..data.steps.len())
            .map(|i| checked.outgoing(i).len())
            .sum();
        assert_eq!(degrees, data.edges.len());

        group.throughput(Throughput::Bytes(source.len() as u64));
        group.bench_function(BenchmarkId::new("with-spans", name), |b| {
            b.iter(|| graaf::from_str_with_spans::<Release>(black_box(&source)).unwrap());
        });
        output(&mut group, name, data, &text);

        group.throughput(Throughput::Elements(data.steps.len() as u64));
        group.bench_function(BenchmarkId::new("outgoing", name), |b| {
            b.iter(|| targets(black_box(&checked)));
        });
        group.bench_function(BenchmarkId::new("reachability", name), |b| {
            b.iter(|| checked.reachability_from(black_box(root)).unwrap());
        });
        group.bench_function(BenchmarkId::new("verify", name), |b| {
            b.iter(|| proof.verify(black_box(data), root));
        });
    }
    for (name, source) in graaf_benchmarks::code_graphs() {
        #[cfg(feature = "edit")]
        editor::<code::Codebase>(&mut group, name, &source);
        let checked = graaf::from_str::<code::Codebase>(&source).unwrap();
        let data = checked.graph();
        let text = graaf::to_string(data).unwrap();
        assert_eq!(
            graaf::from_str::<code::Codebase>(&text).unwrap().graph(),
            data
        );
        output(&mut group, name, data, &text);
        group.throughput(Throughput::Elements(data.nodes.len() as u64));
        group.bench_function(BenchmarkId::new("construct", name), |b| {
            b.iter(|| Checked::new(black_box(data)).unwrap());
        });
        group.bench_function(BenchmarkId::new("outgoing", name), |b| {
            b.iter(|| targets(black_box(&checked)));
        });
    }
    let paragraph = "word ".repeat(200_000);
    let source = format!("Release {{ entry: a a: Run({paragraph:?}) }}");
    let checked = graaf::from_str::<Release>(&source).unwrap();
    let text = graaf::to_string(checked.graph()).unwrap();
    output(&mut group, "long-paragraph", checked.graph(), &text);
    group.finish();
}

criterion_group!(benches, graphs);
criterion_main!(benches);
