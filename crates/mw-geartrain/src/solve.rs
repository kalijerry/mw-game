//! 从每个动力源往外走一遍，定下转速、方向和齿相位，再核对负载。

use crate::{Axis, Cell, Fault, Part, Side, Solved, Train, Turning, MAX_RPM};
use std::collections::{BTreeMap, VecDeque};

/// 一条连接：邻格，转速比，以及咬合时接触点在本齿轮平面里的方向（圈）。
struct Link {
    to: Cell,
    ratio: f64,
    mesh: Option<f64>,
}

fn step(c: Cell, side: Side) -> Cell {
    let mut n = c;
    let i = side.axis.index();
    n[i] = if side.positive {
        n[i].wrapping_add(1)
    } else {
        n[i].wrapping_sub(1)
    };
    n
}

/// 零件在 `side` 这面有没有出轴口。
fn port(part: Part, side: Side) -> bool {
    match part {
        Part::Shaft(a) | Part::Small(a) | Part::Large(a) => a == side.axis,
        Part::Corner(u, v) => side == u || side == v,
        Part::Source { .. } | Part::Load { .. } => true,
    }
}

/// 出轴口上的转速相对这格记录值的倍数。
fn out_factor(part: Part, side: Side) -> f64 {
    match part {
        // 记录值是绕第一个口朝外方向的转速；第二个口朝外方向与它相反。
        Part::Corner(u, v) => {
            if side == u {
                u.sign()
            } else {
                -v.sign()
            }
        }
        _ => 1.0,
    }
}

fn gear(part: Part) -> Option<(Axis, bool)> {
    match part {
        Part::Small(a) => Some((a, false)),
        Part::Large(a) => Some((a, true)),
        _ => None,
    }
}

/// 垂直于轴 `a` 的平面里偏移 `(u, v)` 处的格子。
fn planar(c: Cell, a: Axis, u: i64, v: i64) -> Cell {
    let mut n = c;
    let i = (a.index() + 1) % 3;
    let j = (a.index() + 2) % 3;
    n[i] = n[i].wrapping_add(u.into());
    n[j] = n[j].wrapping_add(v.into());
    n
}

/// 邻接关系；`None` 表示大齿轮和别的齿轮挤在一起。
fn links(parts: &BTreeMap<Cell, Part>, at: Cell, part: Part) -> (Vec<Link>, bool) {
    let mut out = Vec::new();
    let mut crowded = false;
    for axis in Axis::ALL {
        for positive in [false, true] {
            let side = Side { axis, positive };
            let back = Side {
                axis,
                positive: !positive,
            };
            let to = step(at, side);
            let Some(&other) = parts.get(&to) else {
                continue;
            };
            let both_machines = matches!(part, Part::Load { .. } | Part::Source { .. })
                && matches!(other, Part::Load { .. } | Part::Source { .. });
            if both_machines || !port(part, side) || !port(other, back) {
                continue;
            }
            out.push(Link {
                to,
                ratio: out_factor(part, side) / out_factor(other, back),
                mesh: None,
            });
        }
    }
    if let Some((a, large)) = gear(part) {
        for (u, v) in [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)] {
            let to = planar(at, a, u, v);
            let Some((b, other_large)) = parts.get(&to).and_then(|&p| gear(p)) else {
                continue;
            };
            if a != b {
                continue;
            }
            let diagonal = u != 0 && v != 0;
            let ratio = match (large, other_large, diagonal) {
                (false, false, false) => -1.0,
                (true, false, true) => -2.0,
                (false, true, true) => -0.5,
                (true, _, false) | (_, true, false) => {
                    crowded = true;
                    continue;
                }
                _ => continue,
            };
            let turn = (v as f64).atan2(u as f64) / std::f64::consts::TAU;
            out.push(Link {
                to,
                ratio,
                mesh: Some(turn),
            });
        }
    }
    (out, crowded)
}

fn teeth(part: Part) -> f64 {
    if matches!(part, Part::Large(_)) {
        16.0
    } else {
        8.0
    }
}

/// 咬合处一边是齿、一边是齿缝时，对面齿轮的起始角。
fn mesh_phase(from: Part, phase: f64, to: Part, turn: f64) -> f64 {
    let gap = 0.5 - (turn - phase) * teeth(from);
    (turn + 0.5 - gap / teeth(to)).rem_euclid(1.0 / teeth(to))
}

/// 解出全部传动。没有动力源够得着的零件不在结果里。
pub fn solve(parts: &BTreeMap<Cell, Part>) -> Solved {
    let mut solved = Solved::default();
    for (&start, &part) in parts {
        let Part::Source { rpm, .. } = part else {
            continue;
        };
        if solved.cells.contains_key(&start) {
            continue;
        }
        let train = walk(parts, start, rpm, &mut solved);
        solved.trains.push(train);
    }
    solved
}

fn walk(parts: &BTreeMap<Cell, Part>, start: Cell, rpm: f64, solved: &mut Solved) -> Train {
    let id = solved.trains.len();
    let mut train = Train {
        capacity: 0.0,
        demand: 0.0,
        fault: None,
        sources: Vec::new(),
        loads: Vec::new(),
    };
    let first = Turning {
        train: id,
        rpm,
        phase: 0.0,
    };
    solved.cells.insert(start, first);
    let mut queue = VecDeque::from([start]);
    while let Some(at) = queue.pop_front() {
        let here = solved.cells[&at];
        let part = parts[&at];
        match part {
            Part::Source { rpm, capacity } => {
                train.capacity += capacity;
                train.sources.push(at);
                if (here.rpm - rpm).abs() > 1e-6 {
                    train.fault = Some(Fault::Jam);
                }
            }
            Part::Load { impact } => {
                train.demand += impact * here.rpm.abs();
                train.loads.push(at);
                // 机器只吃动力，不往外传。
                continue;
            }
            _ => {}
        }
        if here.rpm.abs() > MAX_RPM {
            train.fault = Some(Fault::TooFast);
            continue;
        }
        let (links, crowded) = links(parts, at, part);
        if crowded {
            train.fault = Some(Fault::Crowded);
        }
        for link in links {
            let rpm = here.rpm * link.ratio;
            if let Some(seen) = solved.cells.get(&link.to) {
                let load = matches!(parts[&link.to], Part::Load { .. });
                if !load && (seen.rpm - rpm).abs() > 1e-6 {
                    train.fault = Some(Fault::Jam);
                }
                continue;
            }
            let phase = match link.mesh {
                Some(turn) => mesh_phase(part, here.phase, parts[&link.to], turn),
                None => here.phase,
            };
            let next = Turning {
                train: id,
                rpm,
                phase,
            };
            solved.cells.insert(link.to, next);
            queue.push_back(link.to);
        }
    }
    if train.fault.is_none() && train.demand > train.capacity + 1e-6 {
        train.fault = Some(Fault::Overload);
    }
    train
}
