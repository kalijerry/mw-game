//! 传动网络确定性广度优先解算：邻接端口、齿轮咬合相位、超速与负载汇总。

use crate::{Axis, Cell, Fault, Part, Side, Solved, Train, Turning, MAX_RPM, RPM_EPS};
use mw_coord::coord;
use std::collections::{BTreeMap, VecDeque};

/// 一条传动边：邻格、转速乘数，以及咬合接触方向（圈，相对本齿轮平面正基底轴）。
struct Link {
    to: Cell,
    ratio: f64,
    mesh: Option<f64>,
}

/// 平面咬合偏移：先 4 个正交邻格，再 4 个斜对角邻格，保证遍历顺序确定。
const PLANAR_OFFSETS: [(i32, i32); 8] = [
    (1, 0),
    (0, 1),
    (-1, 0),
    (0, -1),
    (1, 1),
    (-1, 1),
    (-1, -1),
    (1, -1),
];

fn step(cell: Cell, side: Side) -> Cell {
    let mut next = cell;
    let i = side.axis.index();
    next[i] = if side.positive {
        next[i].wrapping_add(1)
    } else {
        next[i].wrapping_sub(1)
    };
    next
}

fn planar(cell: Cell, axis: Axis, u: i32, v: i32) -> Cell {
    let (ua, va) = axis.plane_axes();
    let mut next = cell;
    next[ua.index()] = next[ua.index()].wrapping_add(coord(u));
    next[va.index()] = next[va.index()].wrapping_add(coord(v));
    next
}

/// 出轴口上的转速相对格子记录值的符号系数。
fn out_factor(part: Part, side: Side) -> f64 {
    match part {
        // 记录值按首个出轴口朝外方向定义；第二个出轴口朝外方向与其相反。
        Part::Corner(a, b) if side == a => a.sign(),
        Part::Corner(_, b) if side == b => -b.sign(),
        _ => 1.0,
    }
}

fn gear_info(part: Part) -> Option<(Axis, bool)> {
    match part {
        Part::Small(axis) => Some((axis, false)),
        Part::Large(axis) => Some((axis, true)),
        _ => None,
    }
}

/// 仅当新故障优先级更高（枚举序更靠前）时覆盖当前停因。
fn record_fault(slot: &mut Option<Fault>, fault: Fault) {
    if slot.is_none_or(|old| fault < old) {
        *slot = Some(fault);
    }
}

/// 收集 `at` 的全部合法出边，并返回是否出现挤齿或非法相邻参数。
fn collect_links(parts: &BTreeMap<Cell, Part>, at: Cell, part: Part) -> (Vec<Link>, Option<Fault>) {
    let mut out = Vec::new();
    let mut fault = None;
    for side in Side::ALL {
        let to = step(at, side);
        let Some(&other) = parts.get(&to) else {
            continue;
        };
        let both_machines = matches!(part, Part::Load { .. } | Part::Source { .. })
            && matches!(other, Part::Load { .. } | Part::Source { .. });
        if both_machines {
            continue;
        }
        let target_side = side.opposite();
        if !part.has_port(side) {
            continue;
        }
        if let Part::Corner(a, b) = other {
            if a.axis == b.axis && (target_side == a || target_side == b) {
                record_fault(&mut fault, Fault::Jam);
                continue;
            }
        }
        if !other.has_port(target_side) {
            continue;
        }
        if !other.is_valid() {
            record_fault(&mut fault, Fault::Jam);
            continue;
        }
        out.push(Link {
            to,
            ratio: out_factor(part, side) / out_factor(other, target_side),
            mesh: None,
        });
    }
    if let Some((axis, large)) = gear_info(part) {
        for (u, v) in PLANAR_OFFSETS {
            let to = planar(at, axis, u, v);
            let Some((other_axis, other_large)) = parts.get(&to).and_then(|&p| gear_info(p)) else {
                continue;
            };
            if axis != other_axis {
                continue;
            }
            let diagonal = u != 0 && v != 0;
            let ratio = match (large, other_large, diagonal) {
                (false, false, false) => -1.0,
                (true, false, true) => -2.0,
                (false, true, true) => -0.5,
                (true, _, false) | (_, true, false) | (true, true, true) => {
                    record_fault(&mut fault, Fault::Crowded);
                    continue;
                }
                (false, false, true) => continue,
            };
            let turn = f64::from(v).atan2(f64::from(u)) / std::f64::consts::TAU;
            out.push(Link {
                to,
                ratio,
                mesh: Some(turn),
            });
        }
    }
    (out, fault)
}

/// 咬合处本齿轮为齿、对面为齿缝时的对面起始相位（圈）。
fn mesh_phase(from: Part, phase: f64, to: Part, turn: f64) -> f64 {
    let from_teeth = f64::from(from.teeth().unwrap_or(1));
    let to_teeth = f64::from(to.teeth().unwrap_or(1));
    let gap = 0.5 - (turn - phase) * from_teeth;
    (turn + 0.5 - gap / to_teeth).rem_euclid(1.0 / to_teeth)
}

/// 解算全部传动网络；遍历与队列严格按坐标和固定方向序，结果完全确定。
///
/// 机器（[`Part::Load`]）只接收动力并计入最先触达它的传动串，不向外传递转速；
/// 两个相邻的动力源或负载之间不直接咬合。没有动力源可达的孤立零件不会写入结果。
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

fn walk(parts: &BTreeMap<Cell, Part>, start: Cell, start_rpm: f64, solved: &mut Solved) -> Train {
    let id = solved.trains.len();
    let mut train = Train {
        capacity: 0.0,
        demand: 0.0,
        fault: None,
        sources: Vec::new(),
        loads: Vec::new(),
    };
    let safe_rpm = if start_rpm.is_finite() {
        start_rpm
    } else {
        0.0
    };
    solved.cells.insert(
        start,
        Turning {
            train: id,
            rpm: safe_rpm,
            phase: 0.0,
        },
    );
    let mut queue = VecDeque::from([start]);
    while let Some(at) = queue.pop_front() {
        let here = solved.cells[&at];
        let part = parts[&at];
        if !part.is_valid() {
            record_fault(&mut train.fault, Fault::Jam);
            if matches!(part, Part::Source { .. }) {
                train.sources.push(at);
            }
            continue;
        }
        match part {
            Part::Source { rpm, capacity } => {
                train.capacity += capacity;
                train.sources.push(at);
                if (here.rpm - rpm).abs() > RPM_EPS {
                    record_fault(&mut train.fault, Fault::Jam);
                }
            }
            Part::Load { impact } => {
                train.demand += impact * here.rpm.abs();
                train.loads.push(at);
                continue;
            }
            _ => {}
        }
        if !here.rpm.is_finite() || here.rpm.abs() > MAX_RPM + RPM_EPS {
            record_fault(&mut train.fault, Fault::TooFast);
            continue;
        }
        let (links, local_fault) = collect_links(parts, at, part);
        if let Some(fault) = local_fault {
            record_fault(&mut train.fault, fault);
        }
        for link in links {
            let rpm = here.rpm * link.ratio;
            if let Some(seen) = solved.cells.get(&link.to) {
                let is_load = matches!(parts[&link.to], Part::Load { .. });
                if !is_load && seen.train == id && (seen.rpm - rpm).abs() > RPM_EPS {
                    record_fault(&mut train.fault, Fault::Jam);
                }
                continue;
            }
            let phase = match link.mesh {
                Some(turn) => mesh_phase(part, here.phase, parts[&link.to], turn),
                None => here.phase,
            };
            solved.cells.insert(
                link.to,
                Turning {
                    train: id,
                    rpm,
                    phase,
                },
            );
            queue.push_back(link.to);
        }
    }
    if train.fault.is_none() && train.demand > train.capacity + RPM_EPS {
        train.fault = Some(Fault::Overload);
    }
    train
}
