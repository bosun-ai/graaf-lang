//! Measure a single warm read, separately from Criterion's timing loops.
use dhat::{HeapStats, Profiler};
use graaf_benchmarks::{Reader, workloads};
use schema::Release;
use std::hint::black_box;

#[path = "../../../examples/codebase/schema.rs"]
mod code;
#[path = "../../../examples/release/schema.rs"]
mod schema;

#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

fn profile<T>(name: &str, reader: Reader, stage: &str, read: impl Fn() -> T) {
    drop(black_box(read()));
    let profiler = Profiler::builder().testing().build();
    let result = black_box(read());
    let stats = HeapStats::get();
    drop(result);
    let remaining = HeapStats::get().curr_bytes;
    drop(profiler);
    assert_eq!(remaining, 0, "{name} {reader:?} {stage} after drop");
    println!(
        "{name},{},{stage},{},{},{},{}",
        reader.name(),
        stats.total_blocks,
        stats.total_bytes,
        stats.max_bytes,
        stats.curr_bytes
    );
}

fn main() {
    println!("case,reader,stage,blocks,total_bytes,peak_bytes,retained_bytes");
    for (name, source) in workloads() {
        measure::<Release>(name, &source);
    }
    for (name, source) in graaf_benchmarks::code_graphs() {
        measure::<code::Codebase>(name, &source);
    }
}

fn measure<G: graaf::GraphSchema + serde::de::DeserializeOwned>(name: &str, source: &str) {
    for reader in Reader::ALL {
        profile(name, reader, "document", || {
            reader.parse::<G>(source).unwrap()
        });
        profile(name, reader, "checked", || {
            reader.checked::<G>(source).unwrap()
        });
    }
}
