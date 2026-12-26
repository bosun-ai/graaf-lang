use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use graaf_benchmarks::{Reader, workloads};
use schema::Release;
use std::hint::black_box;

#[path = "../../../examples/codebase/schema.rs"]
mod code;
#[path = "../../../examples/release/schema.rs"]
mod schema;

fn parsers(c: &mut Criterion) {
    for (name, source) in workloads() {
        benchmark::<Release>(c, name, &source);
    }
    for (name, source) in graaf_benchmarks::code_graphs() {
        benchmark::<code::Codebase>(c, name, &source);
    }
}

fn benchmark<G>(c: &mut Criterion, name: &str, source: &str)
where
    G: graaf::GraphSchema + serde::de::DeserializeOwned + std::fmt::Debug + PartialEq,
{
    let expected = graaf::from_str_at::<G>(name, source).unwrap();
    for reader in Reader::ALL {
        let read = reader.checked::<G>(source).unwrap();
        assert_eq!(read.graph(), expected.graph(), "{name} {reader:?}");
    }

    let mut group = c.benchmark_group("document");

    group.throughput(Throughput::Bytes(source.len() as u64));
    for reader in Reader::ALL {
        group.bench_with_input(BenchmarkId::new(reader.name(), name), source, |b, text| {
            b.iter(|| reader.parse::<G>(black_box(text)).unwrap());
        });
    }
    group.finish();

    let mut group = c.benchmark_group("checked");

    group.throughput(Throughput::Bytes(source.len() as u64));
    for reader in Reader::ALL {
        group.bench_with_input(BenchmarkId::new(reader.name(), name), source, |b, text| {
            b.iter(|| reader.checked::<G>(black_box(text)).unwrap());
        });
    }
    group.finish();
}

criterion_group!(benches, parsers);
criterion_main!(benches);
