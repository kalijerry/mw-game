//! `StepPlan` 与原逐格参考实现的行为等价与周期复用回归测试。

use mw_coord::coord;
use mw_logistics::conveyor::{Cell, Cells, Ports, StepPlan};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

const EAST: [i32; 3] = [1, 0, 0];
const WEST: [i32; 3] = [-1, 0, 0];
const SOUTH: [i32; 3] = [0, 0, 1];
const NORTH: [i32; 3] = [0, 0, -1];

fn ref_feeds(cells: &Cells, from: BlockPos) -> Option<BlockPos> {
    let cell = cells.get(&from)?;
    let to = cell.front(from);
    let next = cells.get(&to)?;
    (!cell.arm && !next.arm && next.front(to) != from).then_some(to)
}

fn ref_step(cells: &mut Cells, moving: &BTreeSet<BlockPos>, ports: &mut dyn Ports) {
    let mut depth: BTreeMap<BlockPos, usize> = BTreeMap::new();
    for &start in moving
        .iter()
        .filter(|p| cells.get(p).is_some_and(|c| !c.arm))
    {
        let (mut path, mut seen, mut at) = (Vec::new(), BTreeSet::new(), Some(start));
        while let Some(p) = at.filter(|p| !depth.contains_key(p) && seen.insert(*p)) {
            path.push(p);
            at = ref_feeds(cells, p);
        }
        let first = at.and_then(|p| depth.get(&p)).map_or(0, |d| d + 1);
        for (d, p) in (first..).zip(path.into_iter().rev()) {
            depth.insert(p, d);
        }
    }
    let mut order: Vec<(usize, BlockPos)> = moving
        .iter()
        .filter(|p| cells.get(p).is_some_and(|c| !c.arm))
        .map(|p| (depth[p], *p))
        .collect();
    order.sort_unstable();
    let hand = |cells: &mut Cells, ports: &mut dyn Ports, from, to, item| match cells.get_mut(&to) {
        Some(next) if next.arm => false,
        Some(next) => {
            let free = next.front(to) != from && next.slots[0].is_none();
            if free {
                next.slots[0] = Some(item);
            }
            free
        }
        None => ports.give(to, from, item),
    };
    let mut fresh: BTreeSet<(BlockPos, usize)> = BTreeSet::new();
    for (_, pos) in order {
        let cell = cells[&pos];
        let to = cell.front(pos);
        if let Some(item) = cell.slots[1].filter(|_| !fresh.contains(&(pos, 1))) {
            if hand(cells, ports, pos, to, item) {
                cells.get_mut(&pos).unwrap().slots[1] = None;
                fresh.insert((to, 0));
            }
        }
        let cell = cells.get_mut(&pos).unwrap();
        if cell.slots[1].is_none() && !fresh.contains(&(pos, 0)) {
            cell.slots[1] = cell.slots[0].take();
            fresh.insert((pos, 1));
        }
    }
    for &pos in moving {
        let Some(cell) = cells.get(&pos).copied().filter(|c| c.arm) else {
            continue;
        };
        let (from, to) = (cell.back(pos), cell.front(pos));
        let mut held = cell.slots[0];
        if let Some(item) = held {
            if hand(cells, ports, pos, to, item) {
                held = None;
                fresh.insert((to, 0));
            }
        }
        if held.is_none() && !cell.digs {
            held = match cells.get_mut(&from) {
                Some(belt) if !belt.arm => (0..2)
                    .rev()
                    .find(|&i| belt.slots[i].is_some() && !fresh.contains(&(from, i)))
                    .and_then(|i| belt.slots[i].take()),
                Some(_) => None,
                None => ports.take(from, pos),
            };
        }
        cells.get_mut(&pos).unwrap().slots[0] = held;
    }
}

#[derive(Default, PartialEq, Eq, Debug)]
struct LogPorts {
    log: Vec<(bool, BlockPos, BlockPos, Option<u32>)>,
    stock: u32,
    room: u32,
    got: u32,
}

impl Ports for LogPorts {
    fn give(&mut self, to: BlockPos, from: BlockPos, item: u32) -> bool {
        let ok = self.got < self.room;
        self.got += u32::from(ok);
        self.log.push((true, to, from, ok.then_some(item)));
        ok
    }
    fn take(&mut self, from: BlockPos, to: BlockPos) -> Option<u32> {
        let item = self.stock.checked_sub(1).map(|n| {
            self.stock = n;
            (n % 5) + 1
        });
        self.log.push((false, from, to, item));
        item
    }
}

#[test]
fn step_plan_matches_reference_across_cycles_junctions_arms_and_quarries() {
    let dirs = [EAST, WEST, SOUTH, NORTH];
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        seed
    };
    for _case in 0..8 {
        let mut cells = Cells::new();
        for z in 0..4 {
            for x in 0..6 {
                let r = next();
                if r % 5 == 0 {
                    continue;
                }
                let arm = r % 7 == 1 || r % 7 == 2;
                let mut cell = Cell::new(arm, dirs[(r as usize >> 4) % 4]);
                cell.digs = arm && r % 7 == 2;
                cell.slots[0] = (r % 3 == 0).then_some((r as u32 % 4) + 1);
                if !arm {
                    cell.slots[1] = (r % 4 == 0).then_some((r as u32 % 4) + 5);
                }
                cells.insert(BlockPos::new(coord(x), 0, coord(z)), cell);
            }
        }
        let mut moving = BTreeSet::new();
        for &p in cells.keys() {
            if next() % 6 != 0 {
                moving.insert(p);
            }
        }
        // 包含不存在于 cells 的坐标，验证与参考实现一样被忽略。
        moving.insert(BlockPos::new(coord(99), 0, 0));
        let mut ref_cells = cells.clone();
        let mut plan_cells = cells;
        let mut plan = StepPlan::new(&plan_cells, &moving);
        let (mut p_ref, mut p_plan) = (
            LogPorts {
                stock: 15,
                room: 12,
                ..LogPorts::default()
            },
            LogPorts {
                stock: 15,
                room: 12,
                ..LogPorts::default()
            },
        );
        for tick in 0..16 {
            if tick == 5 {
                // 模拟采石机或刷石机在周期之间直接改写槽位。
                if let Some((&p, c)) = ref_cells.iter_mut().find(|(_, c)| c.digs) {
                    c.slots[0] = Some(9);
                    plan_cells.get_mut(&p).unwrap().slots[0] = Some(9);
                }
            }
            ref_step(&mut ref_cells, &moving, &mut p_ref);
            plan.step(&mut plan_cells, &mut p_plan);
            assert_eq!(plan_cells, ref_cells, "tick={tick}");
            assert_eq!(p_plan, p_ref, "tick={tick}");
        }
    }
}

#[test]
fn step_plan_handles_belt_cycle_and_stopped_downstream_belt() {
    let mut cells = Cells::new();
    let p00 = BlockPos::new(coord(0), 0, coord(0));
    let p10 = BlockPos::new(coord(1), 0, coord(0));
    let p11 = BlockPos::new(coord(1), 0, coord(1));
    let p01 = BlockPos::new(coord(0), 0, coord(1));
    let mut b00 = Cell::new(false, EAST);
    b00.slots = [Some(1), Some(2)];
    cells.insert(p00, b00);
    cells.insert(p10, Cell::new(false, SOUTH));
    cells.insert(p11, Cell::new(false, WEST));
    cells.insert(p01, Cell::new(false, NORTH));
    // 另一条在转带指向未转动的下游带。
    let a = BlockPos::new(coord(5), 0, coord(0));
    let b = BlockPos::new(coord(6), 0, coord(0));
    let mut ba = Cell::new(false, EAST);
    ba.slots = [None, Some(9)];
    cells.insert(a, ba);
    cells.insert(b, Cell::new(false, EAST));
    let moving = BTreeSet::from([p00, p10, p11, p01, a]);
    let mut ref_cells = cells.clone();
    let mut plan_cells = cells;
    let mut plan = StepPlan::new(&plan_cells, &moving);
    let (mut p_ref, mut p_plan) = (LogPorts::default(), LogPorts::default());
    for tick in 0..8 {
        ref_step(&mut ref_cells, &moving, &mut p_ref);
        plan.step(&mut plan_cells, &mut p_plan);
        assert_eq!(plan_cells, ref_cells, "tick={tick}");
        assert_eq!(p_plan, p_ref, "tick={tick}");
    }
}
