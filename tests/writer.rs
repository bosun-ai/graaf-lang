#[path = "../examples/codebase/schema.rs"]
mod code;
#[path = "../examples/release/schema.rs"]
mod release;

use graaf::{Edge, GraphSchema, Node, NodeKind, from_str, to_string, to_writer};
use serde::{Serialize, Serializer};
use std::{
    cell::Cell,
    error::Error as _,
    io::{self, Write},
    path::Path,
};

const RELEASE: &str = include_str!("../examples/release/release.graaf");
const EXPECTED: &str = r#"Release {
    entry: review

    publish: Run("ship") requires review.pass with { label: "Publish" }

    review: Check

    build: Run("build")

    explain: Run("explain")

    review -> build -> publish
    review -fail-> explain
}
"#;

/// A short writer with an exact failure offset. The caller owns flushing.
struct Pipe {
    remaining: usize,
    bytes: Vec<u8>,
}
impl Write for Pipe {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.remaining == 0 {
            return Err(io::Error::from(io::ErrorKind::BrokenPipe));
        }
        let n = self.remaining.min(data.len()).min(3);
        self.bytes.extend_from_slice(&data[..n]);
        self.remaining -= n;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        panic!("caller flushes")
    }
}
fn pipe(limit: usize) -> Pipe {
    Pipe {
        remaining: limit,
        bytes: Vec::new(),
    }
}

#[test]
fn short_writes_produce_the_original_bytes_and_do_not_flush_the_sink() {
    let graph = from_str::<release::Release>(RELEASE).unwrap();
    let mut output = pipe(usize::MAX);
    to_writer(&mut output, graph.graph()).unwrap();
    assert_eq!(String::from_utf8(output.bytes).unwrap(), EXPECTED);
    assert_eq!(to_string(graph.graph()).unwrap(), EXPECTED);
}

#[test]
fn every_failed_write_reports_the_member_and_preserves_the_io_error() {
    let graph = from_str::<release::Release>(RELEASE).unwrap();
    for (needle, path) in [
        ("Release", "$"),
        ("entry:", "start"),
        ("publish:", "steps[0]"),
        ("build:", "steps[2]"),
        ("-> build", "edges[0]"),
        ("-> publish", "edges[1]"),
        ("-fail->", "edges[2]"),
        ("}\n", "$"),
    ] {
        let offset = EXPECTED.rfind(needle).unwrap();
        let mut output = pipe(offset);
        let err = to_writer(&mut output, graph.graph())
            .unwrap_err()
            .in_document(Path::new("out.graaf"));
        assert_eq!(err.document(), Path::new("out.graaf"));
        assert_eq!(err.path(), path, "{needle} {err}");
        assert_eq!(
            err.source()
                .unwrap()
                .downcast_ref::<io::Error>()
                .unwrap()
                .kind(),
            io::ErrorKind::BrokenPipe
        );
        assert_eq!(output.bytes, &EXPECTED.as_bytes()[..offset]);
    }
}

#[derive(GraphSchema, Serialize)]
#[graaf(header(title), footer(legend))]
struct Map {
    // Deliberately serialize the graph collections before header and entry.
    #[graaf(edges)]
    lines: Vec<Line>,
    #[graaf(nodes)]
    stations: Vec<Station>,
    #[graaf(entry)]
    first: String,
    #[serde(flatten)]
    metadata: Metadata,
}

#[derive(Serialize)]
struct Metadata {
    legend: String,
    title: String,
}

#[derive(Node, Serialize)]
struct Station {
    #[graaf(id)]
    code: String,
    #[graaf(kind)]
    kind: Kind,
    label: Observed,
}
struct Observed(Cell<u8>);
impl Serialize for Observed {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.0.get() == 200 {
            return Err(serde::ser::Error::custom("unavailable label"));
        }
        self.0.set(self.0.get() + 1);
        s.serialize_str("caption")
    }
}

#[derive(NodeKind, Serialize)]
enum Kind {
    Stop,
}

#[derive(Serialize, Edge)]
struct Line {
    #[graaf(from)]
    source: String,
    #[graaf(to)]
    target: String,
}

fn network(count: usize) -> Map {
    Map {
        metadata: Metadata {
            legend: "key".to_string(),
            title: "Δ".to_string(),
        },
        first: "s0".to_string(),
        stations: (0..count)
            .map(|i| Station {
                code: format!("s{i}"),
                kind: Kind::Stop,
                label: Observed(Cell::new(0)),
            })
            .collect(),
        lines: (1..count)
            .map(|i| Line {
                source: format!("s{}", i - 1),
                target: format!("s{i}"),
            })
            .collect(),
    }
}

#[test]
fn a_broken_pipe_stops_before_serializing_the_rest_of_the_graph() {
    let map = network(512);
    let mut out = pipe("Map {\n    title: \"Δ\"\n    entry: s0\n\n    s0:".len());
    assert_eq!(to_writer(&mut out, &map).unwrap_err().path(), "stations[0]");
    assert_eq!(map.stations[0].label.0.get(), 1);
    assert!(map.stations[1..].iter().all(|s| s.label.0.get() == 0));
}

#[test]
fn flattened_headers_and_footers_surround_the_stream_and_long_chains_wrap() {
    let map = network(60);
    let mut output = Vec::new();
    to_writer(&mut output, &map).unwrap();
    let text = String::from_utf8(output).unwrap();
    assert!(text.starts_with("Map {\n    title: \"Δ\"\n    entry: s0\n\n    s0: Stop"));
    assert!(text.ends_with("-> s59\n\n    legend: \"key\"\n}\n"));
    assert!(text.contains(" -> s14\n    s14 -> s15"), "{text}");
    assert!(map.stations.iter().all(|s| s.label.0.get() == 1));
    let offset = text.find("legend:").unwrap();
    assert_eq!(to_writer(pipe(offset), &map).unwrap_err().path(), "legend");
    assert_eq!(text, to_string(&map).unwrap());
}

#[test]
fn mixed_relationships_stream_in_order_and_reopen_unchanged() {
    let graph =
        from_str::<code::Codebase>(include_str!("../examples/codebase/codebase.graaf")).unwrap();
    let mut bytes = Vec::new();
    to_writer(&mut bytes, graph.graph()).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("src -contains-> lib-rs -declares { line: 12 }-> parse"));
    assert_eq!(
        from_str::<code::Codebase>(&text).unwrap().graph(),
        graph.graph()
    );
}

#[test]
fn malformed_rows_report_the_serialized_field_on_both_paths() {
    let mut map = network(4);
    map.lines[1].source = "bad id".to_string();
    assert_eq!(
        to_writer(io::sink(), &map).unwrap_err().path(),
        "lines[1].source"
    );
    assert_eq!(to_string(&map).unwrap_err().path(), "lines[1].source");
}

#[test]
fn a_member_serializer_error_includes_the_key_and_survives_the_writer_boundary() {
    let map = network(5);
    map.stations[2].label.0.set(200);
    let mut prefix = Vec::new();
    let error = to_writer(&mut prefix, &map).unwrap_err();
    assert_eq!(error.path(), "stations[2].label");
    assert!(error.to_string().contains("unavailable label"));
    assert!(error.source().is_some());
    let prefix = String::from_utf8(prefix).unwrap();
    assert!(prefix.contains("s1: Stop") && !prefix.contains("s2: Stop"));
    assert_eq!(map.stations[3].label.0.get(), 0);
}

#[test]
fn errors_in_nested_header_arrays_use_the_same_index_syntax_as_the_reader() {
    #[derive(GraphSchema, Serialize)]
    struct Observations {
        labels: Vec<Observed>,
        #[graaf(nodes)]
        stations: Vec<Station>,
        #[graaf(edges)]
        lines: Vec<Line>,
    }
    let map = Observations {
        labels: vec![Observed(Cell::new(0)), Observed(Cell::new(200))],
        stations: Vec::new(),
        lines: Vec::new(),
    };
    let error = to_writer(io::sink(), &map).unwrap_err();
    assert_eq!(error.path(), "labels[1]");
}
