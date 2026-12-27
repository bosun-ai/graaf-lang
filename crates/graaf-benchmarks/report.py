"""Join Criterion's medians with one heap run, keeping the raw sample data on disk."""

import csv
import json
from pathlib import Path
import sys


def report(criterion: Path) -> None:
    heap = {
        f"{row['stage']}/{row['reader']}/{row['case']}": row
        for row in csv.DictReader(sys.stdin)
    }
    if not heap:
        raise SystemExit("Pipe the CSV from the heap example into this script.")
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow([
        "benchmark", "bytes", "nodes", "samples", "median_us", "median_95pct_low_us",
        "median_95pct_high_us", "allocated_blocks", "allocated_bytes", "peak_bytes",
        "retained_bytes",
    ])
    graph = [path for path in (criterion / "graph").glob("*/*/new")]
    if not graph:
        raise SystemExit(f"No graph benchmarks under {criterion}")
    for directory in sorted({criterion / name / "new" for name in heap}.union(graph)):
        info = json.loads((directory / "benchmark.json").read_text())
        timing = json.loads((directory / "estimates.json").read_text())["median"]
        interval = timing["confidence_interval"]
        if interval["confidence_level"] != 0.95:
            raise SystemExit(f"Expected a 95% confidence interval in {directory}")
        size = info["throughput"]
        samples = json.loads((directory / "sample.json").read_text())["times"]
        usage = heap.get(info["full_id"], {})
        writer.writerow([
            info["full_id"], size.get("Bytes"), size.get("Elements"), len(samples),
            *(f"{value / 1000:.3f}" for value in (
                timing["point_estimate"], interval["lower_bound"], interval["upper_bound"]
            )),
            *(usage.get(key) for key in ("blocks", "total_bytes", "peak_bytes", "retained_bytes")),
        ])


if __name__ == "__main__":
    report(Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/criterion"))
