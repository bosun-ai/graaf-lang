//! Measure loading one schema separately from checking many graphs.
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use graaf::runtime::Schema;
use graaf_benchmarks::code_graphs;
use std::hint::black_box;

#[path = "../../../examples/codebase/schema.rs"]
mod code;

const SCHEMA: &str = include_str!("../../../examples/codebase/codebase.schema.graaf");

fn runtime(c: &mut Criterion) {
    let load = || Schema::from_str_at("codebase.schema.graaf", black_box(SCHEMA)).unwrap();
    c.bench_function("runtime/load", |b| b.iter(load));
    let schema = load();
    let mut group = c.benchmark_group("runtime/check");
    for (name, source) in code_graphs() {
        let derived = || graaf::from_str_at::<code::Codebase>(name, black_box(&source)).unwrap();
        let project = || schema.parse(name, black_box(&source)).unwrap();
        let expected = derived();
        let actual = project();
        // Both readers must preserve all nodes, payloads, arrows and ordering.
        assert_eq!(
            actual.to_string(),
            graaf::to_string(expected.graph()).unwrap()
        );
        drop((expected, actual));
        group.throughput(Throughput::Bytes(source.len() as u64));
        group.bench_function(BenchmarkId::new("derived", name), |b| b.iter(derived));
        group.bench_function(BenchmarkId::new("project", name), |b| b.iter(project));
    }
    group.finish();
}

criterion_group!(benches, runtime);
criterion_main!(benches);
