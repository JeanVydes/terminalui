//! Myers line diff with a bounded effort budget.
//!
//! Lines are interned to ids, the common prefix and suffix are trimmed, and
//! the middle is diffed with Myers' O((N+M)D) algorithm. When the edit
//! distance exceeds the budget the middle is reported as one replaced block
//! rather than spending unbounded time and memory.

use std::collections::HashMap;

/// One step of the edit script, with indices into the original line slices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Op {
    /// The line is unchanged: `old` and `new` point at the same content.
    Equal {
        /// Index in the old lines.
        old: usize,
        /// Index in the new lines.
        new: usize,
    },
    /// The old line was removed.
    Delete {
        /// Index in the old lines.
        old: usize,
    },
    /// The new line was added.
    Insert {
        /// Index in the new lines.
        new: usize,
    },
}

/// Largest edit distance Myers may explore before the middle is collapsed.
const MAX_EDIT_DISTANCE: usize = 512;

/// Diff two line slices, returning the edit script in display order.
pub(super) fn diff(old: &[&str], new: &[&str]) -> Vec<Op> {
    fn intern<'a>(ids: &mut HashMap<&'a str, u32>, line: &'a str) -> u32 {
        let next = ids.len() as u32;
        *ids.entry(line).or_insert(next)
    }

    let mut ids: HashMap<&str, u32> = HashMap::new();
    let a: Vec<u32> = old.iter().map(|line| intern(&mut ids, line)).collect();
    let b: Vec<u32> = new.iter().map(|line| intern(&mut ids, line)).collect();

    let mut prefix = 0;
    while prefix < a.len() && prefix < b.len() && a[prefix] == b[prefix] {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < a.len() - prefix
        && suffix < b.len() - prefix
        && a[a.len() - 1 - suffix] == b[b.len() - 1 - suffix]
    {
        suffix += 1;
    }

    let mut ops = Vec::with_capacity(a.len() + b.len());
    for index in 0..prefix {
        ops.push(Op::Equal {
            old: index,
            new: index,
        });
    }
    let middle = myers(
        &a[prefix..a.len() - suffix],
        &b[prefix..b.len() - suffix],
        MAX_EDIT_DISTANCE,
    );
    match middle {
        Some(script) => ops.extend(script.into_iter().map(|op| shift(op, prefix))),
        None => {
            for old in 0..a.len() - prefix - suffix {
                ops.push(Op::Delete { old: prefix + old });
            }
            for new in 0..b.len() - prefix - suffix {
                ops.push(Op::Insert { new: prefix + new });
            }
        }
    }
    for index in 0..suffix {
        ops.push(Op::Equal {
            old: a.len() - suffix + index,
            new: b.len() - suffix + index,
        });
    }
    ops
}

fn shift(op: Op, offset: usize) -> Op {
    match op {
        Op::Equal { old, new } => Op::Equal {
            old: old + offset,
            new: new + offset,
        },
        Op::Delete { old } => Op::Delete { old: old + offset },
        Op::Insert { new } => Op::Insert { new: new + offset },
    }
}

/// Myers' greedy algorithm, keeping one frontier per edit distance so the
/// script can be recovered by walking back from the end.
fn myers(a: &[u32], b: &[u32], max_d: usize) -> Option<Vec<Op>> {
    let n = a.len() as isize;
    let m = b.len() as isize;
    if n == 0 {
        return Some((0..b.len()).map(|new| Op::Insert { new }).collect());
    }
    if m == 0 {
        return Some((0..a.len()).map(|old| Op::Delete { old }).collect());
    }
    let widest = (n + m) as usize;
    let offset = widest as isize;
    let mut frontier = vec![0isize; 2 * widest + 1];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    for distance in 0..=max_d.min(widest) {
        let d = distance as isize;
        let mut diagonal = -d;
        while diagonal <= d {
            let index = (offset + diagonal) as usize;
            let mut x =
                if diagonal == -d || (diagonal != d && frontier[index - 1] < frontier[index + 1]) {
                    frontier[index + 1]
                } else {
                    frontier[index - 1] + 1
                };
            let mut y = x - diagonal;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            frontier[index] = x;
            diagonal += 2;
        }
        trace.push(frontier.clone());
        if frontier[(offset + (n - m)) as usize] >= n {
            return Some(backtrack(&trace, offset, n, m));
        }
    }
    None
}

/// Walk the saved frontiers back from `(n, m)` and emit the script forward.
fn backtrack(trace: &[Vec<isize>], offset: isize, n: isize, m: isize) -> Vec<Op> {
    let mut reversed = Vec::new();
    let (mut x, mut y) = (n, m);
    for distance in (1..trace.len()).rev() {
        let d = distance as isize;
        let previous = &trace[distance - 1];
        let k = x - y;
        let index = (offset + k) as usize;
        let (previous_k, previous_x) =
            if k == -d || (k != d && previous[index - 1] < previous[index + 1]) {
                (k + 1, previous[index + 1])
            } else {
                (k - 1, previous[index - 1])
            };
        let previous_y = previous_x - previous_k;
        while x > previous_x && y > previous_y {
            x -= 1;
            y -= 1;
            reversed.push(Op::Equal {
                old: x as usize,
                new: y as usize,
            });
        }
        if x == previous_x {
            y -= 1;
            reversed.push(Op::Insert { new: y as usize });
        } else {
            x -= 1;
            reversed.push(Op::Delete { old: x as usize });
        }
    }
    while x > 0 && y > 0 {
        x -= 1;
        y -= 1;
        reversed.push(Op::Equal {
            old: x as usize,
            new: y as usize,
        });
    }
    reversed.reverse();
    reversed
}
