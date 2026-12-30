//! Measure a single warm read or write apart from Criterion's timing loops.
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

fn profile<T>(name: &str, reader: &str, stage: &str, read: impl Fn() -> T) {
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
        reader, stats.total_blocks, stats.total_bytes, stats.max_bytes, stats.curr_bytes
    );
}

fn main() {
    println!("case,reader,stage,blocks,total_bytes,peak_bytes,retained_bytes");
    #[cfg(feature = "runtime")]
    if std::env::args().nth(1).as_deref() == Some("runtime") {
        let load = || {
            graaf::runtime::Schema::from_str_at(
                "codebase.schema.graaf",
                include_str!("../../../examples/codebase/codebase.schema.graaf"),
            )
            .unwrap()
        };
        profile("codebase", "project", "schema", load);
        let schema = load();
        for (name, source) in graaf_benchmarks::code_graphs() {
            profile(name, "derived", "checked", || {
                graaf::from_str_at::<code::Codebase>(name, &source).unwrap()
            });
            profile(name, "project", "checked", || {
                schema.parse(name, &source).unwrap()
            });
        }
        return;
    }
    let output = std::env::args().nth(1).as_deref() == Some("output");
    let directory = std::env::args_os().nth(2).map(std::path::PathBuf::from);
    if let Some(path) = &directory {
        std::fs::create_dir(path).unwrap();
    }
    for (name, source) in workloads() {
        measure::<Release>(name, &source, output, directory.as_deref());
    }
    for (name, source) in graaf_benchmarks::code_graphs() {
        measure::<code::Codebase>(name, &source, output, directory.as_deref());
    }
}

fn measure<G: graaf::GraphSchema + serde::de::DeserializeOwned + serde::Serialize>(
    name: &str,
    source: &str,
    output: bool,
    directory: Option<&std::path::Path>,
) {
    if output {
        let checked = graaf::from_str::<G>(source).unwrap();
        profile(name, "format", "graph", || {
            graaf::to_string(checked.graph()).unwrap()
        });
        profile(name, "stream", "graph", || {
            graaf::to_writer(std::io::sink(), checked.graph()).unwrap();
        });
        if let Some(path) = directory {
            let file = std::fs::File::create_new(path.join(format!("{name}.graaf"))).unwrap();
            let mut writer = std::io::BufWriter::new(file);
            graaf::to_writer(&mut writer, checked.graph()).unwrap();
            std::io::Write::flush(&mut writer).unwrap();
        }
        return;
    }
    for reader in Reader::ALL {
        profile(name, reader.name(), "document", || {
            reader.parse::<G>(source).unwrap()
        });
        profile(name, reader.name(), "checked", || {
            reader.checked::<G>(source).unwrap()
        });
    }
}
