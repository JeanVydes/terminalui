# Headless rendering benchmark

```sh
cargo bench --locked --offline -p terminalui --bench headless > headless.csv
python3 docs/benchmarks/summarize.py headless.csv
```

The release-mode harness draws a real retained tree through ratatui's
`Terminal<TestBackend>`, including layout, rendering, buffer diff and
in-memory backend writes. It has no external network, model, credential,
TTY, random seed or filesystem data dependency. Ensure Cargo dependencies
are already cached before running offline.

Each case warms up for 60 updates, then measures 15 independent groups of
60 updates of simulated 16 ms. Elapsed time uses the monotonic process clock.
Reported distributions are *group means per update*, not individual-frame
latency percentiles. The initial frame, scene construction, warm-up and CSV
writing are outside the timed window. CPU contention and host hardware
influence these measurements. Do not treat them as terminal emulator latency,
power draw, heap allocation counts, or portable performance gates.

* `idle_forced` redraws a static tree every update; `idle_demand` processes the
  same synthetic ticks but submits only requested redraws. A real idle host can
  avoid even these synthetic ticks by blocking until external input.
* `timed_spinner` renders at glyph transitions, not every synthetic tick.
* `edit_row` changes a real text node and draws its containing tree every time.

The frame counts are workload invariants. This is a same-build comparison of
driving strategies, not a claim about performance of an older git revision.

See the [measured results and raw samples](results.md).
