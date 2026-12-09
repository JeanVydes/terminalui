# Local headless measurement

Workload: the accompanying headless benchmark; library revision `0d5b712`.

Environment: x86_64 Linux 7.3.6, Intel Core i5-11400, Rust 1.94.1, optimized Cargo bench profile. Other workstation processes were running. Collected 2026-12-09.

Source: [120 raw groups](headless.csv). Stats below come from summarize.py. These are medians and nearest-rank P95s over per-group means, not individual frame percentiles.

| Journey | Cells | Updates | Frames | Median us/update | P95 us/update |
|---|---:|---:|---:|---:|---:|
| idle_forced | 80x24 | 900 | 900 | 154.68 | 197.57 |
| idle_demand | 80x24 | 900 | 0 | 0.87 | 1.43 |
| timed_spinner | 80x24 | 900 | 160 | 27.30 | 42.27 |
| edit_row | 80x24 | 900 | 900 | 151.07 | 178.22 |
| idle_forced | 160x48 | 900 | 900 | 424.93 | 448.41 |
| idle_demand | 160x48 | 900 | 0 | 1.60 | 1.70 |
| timed_spinner | 160x48 | 900 | 160 | 79.50 | 87.08 |
| edit_row | 160x48 | 900 | 900 | 430.53 | 469.44 |
