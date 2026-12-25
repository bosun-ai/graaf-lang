use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use graaf_benchmarks::{Reader, workloads};
use schema::Release;
use std::hint::black_box;

#[path = "../../../examples/release/schema.rs"]
mod schema;

fn parsers(c: &mut Criterion) {
    let inputs = workloads();
    for (name, source) in &inputs {
        let expected = graaf::from_str_at::<Release>(name, source).unwrap();
        for reader in Reader::ALL {
            let read = reader.checked::<Release>(source).unwrap();
            assert_eq!(read.graph(), expected.graph(), "{name} {reader:?}");
        }
    }

    let mut group = c.benchmark_group("document");
    for (name, source) in &inputs {
        group.throughput(Throughput::Bytes(source.len() as u64));
        for reader in Reader::ALL {
            group.bench_with_input(
                BenchmarkId::new(reader.name(), name),
                source.as_str(),
                |b, text| {
                    b.iter(|| reader.parse::<Release>(black_box(text)).unwrap());
                },
            );
        }
    }
    group.finish();

    let mut group = c.benchmark_group("checked");
    for (name, source) in &inputs {
        group.throughput(Throughput::Bytes(source.len() as u64));
        for reader in Reader::ALL {
            group.bench_with_input(
                BenchmarkId::new(reader.name(), name),
                source.as_str(),
                |b, text| {
                    b.iter(|| reader.checked::<Release>(black_box(text)).unwrap());
                },
            );
        }
    }
    group.finish();
}

criterion_group!(benches, parsers);
criterion_main!(benches);
