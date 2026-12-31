# Comparing Graaf readers

Graaf uses the handwritten reader. In this run it read all eight inputs faster than the experimental Pest reader. Checking the 100,000-edge code index took 84.47 ms with the handwritten reader and 254.21 ms with Pest. Both produced the same typed graph.

## Reading a project schema

Use the [schema benchmark](../crates/graaf-benchmarks/benches/schemas.rs) to measure a schema read separately from each graph read. Both readers use the same parser. One builds the derived [code index](../examples/codebase/schema.rs) and the other reads its [project schema](../examples/codebase/codebase.schema.graaf). The benchmark checks identical formatted output for all three inputs before timing. The payload types differ. For example, a use has a Rust enum in the derived graph and a string in the project graph.

```sh
cargo test -p graaf-benchmarks --benches --locked
cargo bench -p graaf-benchmarks --bench schemas --locked
cargo run --release -p graaf-benchmarks --example heap --locked -- schemas
```

The heap report separates loading the schema from the memory used by a checked graph. The latter excludes the source string and already loaded schema. Node IDs borrow the document. Kind names and record keys borrow the schema. Each row releases its temporary object as soon as the reader has checked its values. These native measurements exclude the cost of transferring data to another language.

## Reproduce the comparison

Run from the Graaf workspace root on a quiet machine. The first command checks both suites without timing them.

```sh
cargo test -p graaf-benchmarks --benches --locked
cargo bench -p graaf-benchmarks --bench parsers --bench graphs --locked
cargo run --release -p graaf-benchmarks --example heap --locked
```

To measure [source formatting](editing.md#format-a-document), enable the editor in the heap example.

```sh
cargo run --release -p graaf-benchmarks --example heap --locked --features edit -- editor
```

`open` measures a new document with its graph and syntax positions. `format-document` starts with that document already open. It reports additional allocations for the checked replacement, including the comparison. The input stays live throughout and its memory is excluded. Each row reports total allocation count, total bytes allocated, peak live bytes and bytes retained by the result.

Filter by stage, reader or workload. Save a baseline to compare two revisions on the same machine.

```sh
cargo bench -p graaf-benchmarks --bench parsers --locked -- chain-10000 --save-baseline before
# After changing the parser
cargo bench -p graaf-benchmarks --bench parsers --locked -- chain-10000 --baseline before
```

[Criterion](../crates/graaf-benchmarks/benches/parsers.rs) measures one in-memory read per iteration. It also reports throughput in input bytes per second. It builds the inputs and checks typed equality against `graaf::from_str` before timing. Each iteration passes the input through `std::hint::black_box`, returns the result to Criterion and includes its destruction. There is no file I/O, formatting or heap instrumentation inside the measured loop.

- **Document** includes identifying the graph type, interpreting the schema, reading payloads and constructing the same borrowed node and edge records. The Pest reader walks its pairs to produce those records. Stopping at the pairs would leave part of the work out.
- **Checked** starts from the same text and includes the document stage, Serde decoding, building the adjacency index and the graph rules selected by the host type. The [release schema](../examples/release/schema.rs) owns its identifiers. The release and branch inputs also exercise `requires`.

The [comparison crate](../crates/graaf-benchmarks) compiles the [production parser](../crates/graaf-format/src/parser.rs) and private document types directly. This keeps the production API small. The [Pest grammar](../crates/graaf-benchmarks/src/graaf.pest) and [adapter](../crates/graaf-benchmarks/src/peg.rs) are experimental. The [tests](../crates/graaf-benchmarks/src/tests.rs) compare typed graphs and outgoing routes and cover malformed input, unknown names, typed map entries, quoted data and a bypass of a required result. The comparison covers successful reads on these inputs. It does not establish equivalence for every possible document, failure diagnostics or editor completions.

### Compare editor costs with a base revision

From a clean checkout, run the [PR measurement script](../scripts/measure-editor.sh)
with a local base revision and a fresh output directory.

```sh
sh scripts/measure-editor.sh origin/main target/editor-comparison
```

Both revisions use the same runner. Criterion takes 20 samples per operation
on a chain with 10,000 nodes and a code index with 5,001 nodes and 10,000 edges.
The checked reader runs with default features on both revisions, in both
orders. `change.txt` compares the checkout with the base. `reverse.txt`
compares the base with the checkout, so its sign is reversed. Only then
does the script enable `edit` for the new opening and formatting measurements.

The `document-format` artifact contains `measurements.csv` with medians, 95%
confidence intervals and heap figures for the new revision. It also includes
the base and checkout IDs, base heap counts in `base-heap.csv`, sample data and\noutput from the [editor example](../examples/edit.rs).
Use these timings to investigate changes. Runner load varies, so CI checks
that the measurements exist and leaves the timing comparison to the reviewer.

### Add a workload

Add another release-shaped input in [workloads.rs](../crates/graaf-benchmarks/src/workloads.rs). The correctness test, Criterion groups and heap profile all use that list. For a different host schema, follow the [benchmark](../crates/graaf-benchmarks/benches/parsers.rs) and pass your own graph type to `Reader::parse` and `Reader::checked`. Keep the comparison with the public reader outside the loop.

When testing inside a host application, keep its existing lockfile and check which versions Cargo selected. This workspace locks Pest 2.9.5. The comparison crate also works with Pest 2.8.6. A host that already uses Pest for other features can run the experiment with its own version.

## Workloads

Each [code index](../examples/codebase/schema.rs) has one directory, a file and a symbol per source file, and four relationships per file. A chain connects the directory to a file, its declaration and its use of another symbol. A separate reference carries a line number. These cases exercise unit, newtype and record variants, mixed chains, parallel edges, cycles and both endpoint constraints.

## Local measurements

Apple M3 Max, macOS 26.3.1, Rust 1.99.0 for `aarch64-apple-darwin`, Cargo bench profile, Criterion 0.8.2 and Pest 2.9.5. Each row uses the median of 100 samples after a three-second warm-up with a five-second measurement target. The machine was also running desktop applications. Timings are local observations. CI checks the workloads without enforcing timing thresholds.

| [Input](../crates/graaf-benchmarks/src/workloads.rs) | Bytes | Document, handwritten | Document, Pest | Checked, handwritten | Checked, Pest | Pest / handwritten, checked |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Release](../examples/release/release.graaf) | 231 | 1.22 µs | 9.88 µs | 3.85 µs | 12.63 µs | 3.28× |
| Chain of 100 nodes | 2,981 | 15.88 µs | 179.73 µs | 58.54 µs | 222.88 µs | 3.81× |
| Chain of 10,000 nodes | 356,679 | 1.54 ms | 18.73 ms | 5.80 ms | 22.99 ms | 3.96× |
| 1,000 branches sharing one requirement | 100,607 | 565.37 µs | 3.32 ms | 1.24 ms | 3.97 ms | 3.20× |
| One 64 KiB block string | 65,600 | 26.87 µs | 68.07 µs | 27.46 µs | 69.42 µs | 2.53× |
| Code index, 1,000 edges | 42,295 | 301.48 µs | 1.79 ms | 768.58 µs | 2.27 ms | 2.95× |
| Code index, 10,000 edges | 445,045 | 3.08 ms | 19.64 ms | 7.87 ms | 24.19 ms | 3.07× |
| Code index, 100,000 edges | 4,675,045 | 33.66 ms | 202.06 ms | 84.47 ms | 254.21 ms | 3.01× |

The two stages are timed independently. Subtracting their medians gives only an approximation of the additional work.

## Heap usage

The [heap probe](../crates/graaf-benchmarks/examples/heap.rs) warms each case once, then measures one read with dhat. Retained bytes are measured with the result live. The probe checks that dropping it releases every tracked byte. Source text, stack usage, allocator overhead and profiler bookkeeping are excluded.

| Checked read | Handwritten peak bytes | Pest peak bytes | Retained bytes, either reader |
| --- | ---: | ---: | ---: |
| [Release](../examples/release/release.graaf) | 1,607 | 8,112 | 665 |
| Chain of 100 nodes | 26,523 | 101,456 | 16,407 |
| Chain of 10,000 nodes | 3,157,139 | 7,733,328 | 1,706,605 |
| 1,000 branches sharing one requirement | 918,167 | 2,157,228 | 199,668 |
| One 64 KiB block string | 65,978 | 83,599 | 65,645 |
| Code index, 1,000 edges | 492,507 | 1,766,579 | 106,861 |
| Code index, 10,000 edges | 5,373,511 | 15,622,023 | 1,095,361 |
| Code index, 100,000 edges | 52,082,679 | 132,545,431 | 15,410,333 |

The compact index for 50,001 nodes and 100,000 edges takes 1,000,008 bytes. The rest of the retained heap belongs to the host graph. The reader keeps the edge kind and its payload in the host’s enum. Endpoint rules are shared by all edges of that kind. See [the layout](checks.md#memory-and-performance).

For the 10,000-node plain chain the [previous run](../benchmarks/apple-m3-max.csv) retained 1,706,605 bytes and peaked at 3,288,211 bytes. The new reader retains the same number of bytes and peaks at 3,157,139 bytes. Optional temporary payloads and metadata are stored behind pointers so that an empty edge record stays small.

## Graph operations

The [graph benchmark](../crates/graaf-benchmarks/benches/graphs.rs) separates graph construction from decoding. `Checked::new(&graph)` borrows the already decoded data, resolves identifiers, checks both endpoint kinds and builds the adjacency index. Traversal reuses that index and sums every destination position.

| Code index edges | Nodes | Construct from a borrowed graph | Scan all outgoing edges |
| ---: | ---: | ---: | ---: |
| 1,000 | 501 | 38.06 µs | 0.84 µs |
| 10,000 | 5,001 | 396.44 µs | 8.24 µs |
| 100,000 | 50,001 | 4.75 ms | 83.55 µs |

The release-shaped graphs also exercise formatting, source locations and reachability. Verification uses a witness created outside its timing loop and reads the host data independently of the adjacency index.

| Operation on the 10,000-node chain | Median |
| --- | ---: |
| Read, check and retain a source map | 13.57 ms |
| Format the typed graph | 4.07 ms |
| Scan all adjacency lists and sum the target indices | 10.97 µs |
| Produce a reachability witness | 33.53 µs |
| Verify the witness | 421.05 µs |

The [measurement table](../benchmarks/typed-edges-apple-m3-max.csv) records 63 medians and 95% confidence intervals. Its heap columns come from the separate 32-case parser run. Empty cells mean the quantity was not measured. Throughput uses input bytes when reading, output bytes when formatting and node count for construction, traversal and witness operations. The figures describe native Rust calls and exclude language binding overhead.

Run both benchmark targets before exporting a fresh table. Criterion stores the per-iteration counts and times in each case’s `new/sample.json`. Use a clean Criterion output directory to avoid mixing revisions.

```sh
export CRITERION_HOME="$(mktemp -d)"
cargo bench -p graaf-benchmarks --locked --bench parsers --bench graphs
cargo run --release -p graaf-benchmarks --example heap --locked \
  | python3 crates/graaf-benchmarks/report.py "$CRITERION_HOME" > target/measurements.csv
```

## Streaming output

Use `to_writer` to write directly into a buffered destination. The input graph has already been checked and remains live outside the measurement. Formatting to a string also benefits from processing one member at a time. The streaming figures use `std::io::sink()`. They exclude destination storage and filesystem costs. Peak refers to simultaneously live allocations measured by dhat, excluding allocator bookkeeping and stack use.

| Input | Previous string time | New string time | Stream time | Previous peak | String peak | Stream peak |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Release | 2.37 µs | 2.48 µs | 2.44 µs | 7,365 B | 1,543 B | 1,415 B |
| 10,000-node chain | 4.05 ms | 3.56 ms | 3.52 ms | 13,596,643 B | 524,941 B | 685 B |
| 1,000 branches | 829 µs | 850 µs | 842 µs | 2,039,895 B | 132,389 B | 1,445 B |
| 64 KiB block | 29.65 µs | 29.33 µs | 28.98 µs | 189,094 B | 189,062 B | 145,030 B |
| 100,000-edge code index | 63.41 ms | 57.18 ms | 56.61 ms | 215,104,756 B | 8,390,608 B | 2,064 B |

The [raw results](../benchmarks/writer-apple-m3-max.csv) include output bytes, sample counts, median confidence intervals, allocation counts, cumulative bytes, peak and retained heap. For the large code index, the stream still allocated about 214 MB cumulatively across many short-lived rows and retained zero bytes. Large individual records and graph-level metadata can dominate peak memory. Small examples can take slightly longer.

The comparison used Rust 1.99.0 on macOS 26.3.1, Apple M3 Max, Criterion 0.8.2, 30 samples, a one-second warm-up and a three-second measurement target. The previous implementation is `5c59e0c` with the same string measurement added for the code inputs. All eight streams matched that implementation's bytes. These local runs measure formatter behavior. They exclude parsing and model execution.

```sh
export CRITERION_HOME="$(mktemp -d)"
cargo bench --locked -p graaf-benchmarks --bench graphs -- \
  'graph/(format|stream)/' --warm-up-time 1 --measurement-time 3 --sample-size 30 --noplot
cargo run --release --locked -p graaf-benchmarks --example heap -- output \
  | python3 crates/graaf-benchmarks/report.py "$CRITERION_HOME"
```

Pass a new directory name after `output` to save each stream for byte comparison. The Criterion suite also compares each stream with the in-memory string and reopens it before timing.
