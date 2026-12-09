"""Summarize the CSV emitted by cargo bench --bench headless (no dependencies)."""
import csv
import math
import statistics
import sys

with open(sys.argv[1], newline="", encoding="utf-8") as src:
    rows = list(csv.DictReader(src))
print("| Journey | Cells | Updates | Frames | Median us/update | P95 us/update |")
print("|---|---:|---:|---:|---:|---:|")
for key in dict.fromkeys((r["journey"], r["width"], r["height"]) for r in rows):
    group = [r for r in rows if (r["journey"], r["width"], r["height"]) == key]
    times = sorted(int(r["total_ns"]) / int(r["updates"]) / 1000 for r in group)
    print(f"| {key[0]} | {key[1]}x{key[2]} | {sum(int(r['updates']) for r in group)} "
          f"| {sum(int(r['frames']) for r in group)} | {statistics.median(times):.2f} "
          f"| {times[math.ceil(.95 * len(times)) - 1]:.2f} |")
