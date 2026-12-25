# Comparing Graaf readers

Keep the handwritten reader for now. It used less peak heap and read all five inputs faster in this run. The biggest difference showed up in long chains. The smallest showed up in a single large block of text.

## Reproduce the comparison

Run from the Graaf workspace root on a quiet machine. The first command checks both suites without timing them.

```sh
cargo test -p graaf-benchmarks --benches --locked
cargo bench -p graaf-benchmarks --bench parsers --locked
cargo run --release -p graaf-benchmarks --example heap --locked
```

Filter by stage, reader or workload. Save a baseline to compare two revisions on the same machine.

```sh
cargo bench -p graaf-benchmarks --bench parsers --locked -- chain-10000 --save-baseline before
# After changing the parser
cargo bench -p graaf-benchmarks --bench parsers --locked -- chain-10000 --baseline before
```

[Criterion](../crates/graaf-benchmarks/benches/parsers.rs) measures one in-memory read per iteration. It also reports throughput in input bytes per second. It builds the inputs and checks typed equality against `graaf::from_str` before timing. Each iteration passes the input through `std::hint::black_box`, returns the result to Criterion and includes its destruction. There is no file I/O, formatting or heap instrumentation inside the measured loop.

- **Document** includes identifying the graph type, interpreting the schema, reading payloads and constructing the same borrowed node and edge records. The Pest reader walks its pairs to produce those records. Stopping at the pairs would leave part of the work out.
- **Checked** starts from the same text and includes the document stage, Serde decoding, building the adjacency index and the graph rules selected by the host type. The [release schema](../examples/release/schema.rs) owns its identifiers. The release and branch inputs also exercise `requires`.

The [comparison crate](../crates/graaf-benchmarks) compiles the [production parser](../crates/graaf-format/src/parser.rs) and private document types directly. This keeps the production API small. The [Pest grammar](../crates/graaf-benchmarks/src/graaf.pest) and [adapter](../crates/graaf-benchmarks/src/peg.rs) are experimental. The [tests](../crates/graaf-benchmarks/src/tests.rs) compare typed graphs and outgoing routes and cover malformed input, unknown names, parameters, quoted data and a bypass of a required result. The comparison covers successful reads on these inputs. It does not establish equivalence for every possible document, failure diagnostics or editor completions.

### Add a workload

Add another release-shaped input in [workloads.rs](../crates/graaf-benchmarks/src/workloads.rs). The correctness test, Criterion groups and heap profile all use that list. For a different host schema, follow the [benchmark](../crates/graaf-benchmarks/benches/parsers.rs) and pass your own graph type to `Reader::parse` and `Reader::checked`. Keep the comparison with the public reader outside the loop.

When testing inside a host application, keep its existing lockfile and check which versions Cargo selected. This workspace locks Pest 2.9.5. The comparison crate also works with Pest 2.8.6. A host that already uses Pest for other features can run the experiment with its own version.

## Local measurements

Apple M3 Max, macOS 26.3.1, Rust 1.99.0 for `aarch64-apple-darwin`, Cargo bench profile, Criterion 0.8.2 and Pest 2.9.5. Each row uses the median of 100 samples after a three-second warm-up with a five-second measurement target. The machine was also running desktop applications. Timings are local observations. CI checks the workloads without enforcing timing thresholds.

| [Input](../crates/graaf-benchmarks/src/workloads.rs) | Bytes | Document, handwritten | Document, Pest | Checked, handwritten | Checked, Pest | Pest / handwritten, checked |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Release](../examples/release/release.graaf) | 231 | 1.22 µs | 9.29 µs | 4.11 µs | 12.25 µs | 2.98× |
| Chain of 100 nodes | 2,981 | 16.84 µs | 159.49 µs | 59.51 µs | 202.27 µs | 3.40× |
| Chain of 10,000 nodes | 356,679 | 1.71 ms | 16.56 ms | 5.95 ms | 21.61 ms | 3.63× |
| 1,000 branches sharing one requirement | 100,607 | 551.77 µs | 3.08 ms | 1.33 ms | 3.87 ms | 2.91× |
| One 64 KiB block string | 65,600 | 27.05 µs | 69.00 µs | 27.85 µs | 70.06 µs | 2.52× |

The document stage on the 10,000-node chain took 9.71× as long with Pest. Both readers then pay for typed decoding and graph construction, which narrows the difference to 3.63× for a checked read. The two stages are timed independently, so subtracting their medians gives only an approximation of the additional work.

Criterion stores the full distributions and confidence intervals under `target/criterion/<stage>/<reader>/<case>/new/`. The table uses `median.point_estimate` in `estimates.json` in nanoseconds. The central value printed in the terminal can instead be the regression slope or mean.

## Heap usage

The separate [heap example](../crates/graaf-benchmarks/examples/heap.rs) uses dhat 0.3.3. Each measurement warms the reader first, enables tracking for one read and records live bytes while the result is still held. It checks that dropping the result releases every tracked byte. Source text, stack usage, allocator overhead and profiler bookkeeping are excluded.

| Checked read | Handwritten peak bytes | Pest peak bytes | Retained bytes, either reader |
| --- | ---: | ---: | ---: |
| Release | 2,330 | 7,856 | 665 |
| Chain of 100 nodes | 27,547 | 102,480 | 16,407 |
| Chain of 10,000 nodes | 3,288,211 | 7,864,400 | 1,706,605 |
| 1,000 branches | 927,037 | 2,165,420 | 199,668 |
| One 64 KiB block string | 66,651 | 83,599 | 65,645 |

Both readers retain the same checked graph. Peak usage includes temporary parsing storage. The branches illustrate why allocation counts alone can mislead. Pest allocated 30,095 blocks and the handwritten reader allocated 31,059, yet the peak with Pest was 2.34× as high. The CSV also reports total allocated bytes and the document stage separately.

## Graph operations

The [graph benchmark](../crates/graaf-benchmarks/benches/graphs.rs) uses the same five inputs. It checks graph equality after printing, verifies a witness and counts all outgoing edges before timing. The source map case includes a complete read. The other cases reuse the checked graph. Verification uses a witness created outside its timing loop and reads the host data independently of the adjacency index.

| Operation on the 10,000-node chain | Median |
| --- | ---: |
| Read, check and retain a source map | 13.34 ms |
| Format the typed graph | 4.09 ms |
| Scan all adjacency lists and sum the target indices | 10.94 µs |
| Produce a reachability witness | 32.46 µs |
| Verify the witness | 445.87 µs |

The [measurement table](../benchmarks/apple-m3-max.csv) records 45 medians and 95% confidence intervals. Its heap columns come from the separate 20-case parser run. Empty cells mean the quantity was not measured. Throughput uses input bytes when reading, output bytes when formatting and node count for traversal and witness operations. The two suites ran separately on the same machine. The figures describe native Rust calls and exclude language binding overhead.

Run both benchmark targets before exporting a fresh table. Criterion stores the per-iteration counts and times in each case's `new/sample.json`. Use a clean Criterion output directory to avoid mixing revisions. When `CARGO_TARGET_DIR` is set, pass the path to its `criterion` directory as the script's first argument.

```sh
cargo bench -p graaf-benchmarks --locked --bench parsers --bench graphs
cargo run --release -p graaf-benchmarks --example heap --locked \
  | python3 crates/graaf-benchmarks/report.py > target/measurements.csv
```
