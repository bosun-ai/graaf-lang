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
    if std::env::args().nth(1).as_deref() == Some("schemas") {
        let load = || {
            graaf::Schema::from_str_at(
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
    let mode = std::env::args().nth(1).unwrap_or_default();
    let mut args = std::env::args_os().skip(2);
    let directory = if mode == "output" {
        args.next().map(std::path::PathBuf::from)
    } else {
        None
    };
    let cases: Vec<_> = args.collect();
    let include = |name: &str| cases.is_empty() || cases.iter().any(|case| case == name);
    if let Some(path) = &directory {
        std::fs::create_dir(path).unwrap();
    }
    for (name, source) in workloads().into_iter().filter(|(name, _)| include(name)) {
        measure::<Release>(name, &source, &mode, directory.as_deref());
    }
    for (name, source) in graaf_benchmarks::code_graphs().filter(|(name, _)| include(name)) {
        measure::<code::Codebase>(name, &source, &mode, directory.as_deref());
    }
}

fn measure<G: graaf::GraphSchema + serde::de::DeserializeOwned + serde::Serialize>(
    name: &str,
    source: &str,
    mode: &str,
    directory: Option<&std::path::Path>,
) where
    G::Node: serde::Serialize,
    G::Edge: serde::Serialize,
{
    if mode == "checked" {
        profile(name, "handwritten", "checked", || {
            Reader::Handwritten.checked::<G>(source).unwrap()
        });
        return;
    }
    #[cfg(feature = "edit")]
    if mode == "editor" {
        profile(name, "open", "graph", || {
            graaf::Document::<G>::parse(name, source).unwrap()
        });
        let doc = graaf::Document::<G>::parse(name, source).unwrap();
        profile(name, "format-document", "graph", || doc.format().unwrap());
        return;
    }
    if mode == "output" {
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
