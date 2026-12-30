//! 随机拆放方块，沿用旧结果的重建要和从头重建逐项一致。
use super::Hold;
use crate::cell::{Cell, Cell3, Part, DIRS};
use crate::craft::{Craft, CraftId};
use crate::grid::{step, Grid};
use crate::seal::rooms;
use crate::skin::center;
use crate::{Tune, World};
use mw_motion::Pose;
use std::collections::{BTreeMap, BTreeSet};

const HULL: Cell = Cell::block(1.0, 100.0);
const CLOTH: Cell = Cell::part(0.1, 100.0, Part::Envelope);

/// 可重复的随机数。
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 33) % n
    }

    fn cell(&mut self, size: Cell3) -> Cell3 {
        size.map(|v| self.roll(v as u64) as i32)
    }
}

/// 带两道隔舱、一层甲板的敞口船壳，前部上面是一个气囊。
fn ship() -> Grid {
    let mut g = Grid::new();
    for x in 0..13 {
        for y in 0..5 {
            for z in 0..6 {
                let wall = x % 4 == 0 || y == 0 || z == 0 || z == 5 || (y == 3 && x < 8);
                if wall {
                    g.set([x, y, z], HULL);
                }
                if x < 5 && (x % 4 == 0 || z % 5 == 0 || y == 4) {
                    g.set([x, y + 4, z], if y == 0 { HULL } else { CLOTH });
                }
            }
        }
    }
    g
}

/// 不沿用任何旧结果的直白写法。
fn plain(grid: &Grid, old: &[Hold]) -> Vec<Hold> {
    let wall = |c: &Cell3| grid.get(*c).is_some_and(|b| b.solid && b.watertight);
    let around = |c: Cell3| DIRS.map(|d| step(c, d));
    let make = |cells: &[Cell3], gas: bool, breached: bool, flood: f32| {
        let set: BTreeSet<_> = cells.iter().copied().collect();
        let openings = cells.iter().flat_map(|&c| {
            let open = around(c)
                .into_iter()
                .filter(|n| !set.contains(n) && !wall(n));
            open.map(move |n| (center(c) + center(n)) * 0.5)
        });
        let at: Vec<_> = cells.iter().map(|&c| center(c)).collect();
        Hold {
            openings: openings.collect(),
            raw_cells: cells.to_vec(),
            flood_center: super::mean_pos(&at),
            cells: at,
            gas,
            breached,
            flood,
            free_surface_i: (0.0, 0.0),
        }
    };
    let owner: BTreeMap<Cell3, usize> = old
        .iter()
        .enumerate()
        .filter(|(_, h)| !h.gas)
        .flat_map(|(i, h)| h.raw_cells.iter().map(move |&c| (c, i)))
        .collect();
    let mut claimed = BTreeSet::new();
    let mut out = Vec::new();
    for r in rooms(grid) {
        let mut shared = BTreeMap::<usize, usize>::new();
        for i in r.cells.iter().filter_map(|c| owner.get(c)) {
            *shared.entry(*i).or_default() += 1;
        }
        let mut best = (0, 0.0);
        for (i, n) in shared {
            if n > best.0 {
                best = (n, old[i].flood);
            }
        }
        claimed.extend(r.cells.iter().copied());
        out.push(make(&r.cells, r.gas, false, best.1));
    }
    let (lo, hi) = grid.bounds().expect("船不是空的");
    for o in old.iter().filter(|h| !h.gas) {
        let lost: Vec<Cell3> = o
            .raw_cells
            .iter()
            .copied()
            .filter(|c| (0..3).all(|i| c[i] >= lo[i] && c[i] <= hi[i]))
            .filter(|c| !claimed.contains(c) && !grid.get(*c).is_some_and(|b| b.solid))
            .collect();
        let walls = lost.iter().flat_map(|&c| around(c)).filter(|n| wall(n));
        if lost.is_empty() || walls.count() < 3 {
            continue;
        }
        claimed.extend(lost.iter().copied());
        out.push(make(&lost, false, true, o.flood));
    }
    out
}

fn check(world: &World, id: CraftId, old: &[Hold], at: &str) {
    let craft = &world.crafts[&id];
    assert_eq!(craft.holds, plain(&craft.grid, old), "舱室 {at}");
    let fresh = Craft::new(craft.grid.clone(), craft.body, &Tune::default(), false);
    assert_eq!(craft.faces, fresh.faces, "外表面 {at}");
    assert_eq!(craft.pieces, fresh.pieces, "分段 {at}");
    // 新造的那辆没有进水历史，船壳标注要拿同一批舱室来比。
    let hydro = crate::hydro_geom::build_hydro_cells(&craft.grid, &craft.holds);
    assert_eq!(craft.hydro_cells, hydro, "水动力格 {at}");
    let solid: BTreeSet<Cell3> = craft
        .grid
        .iter()
        .filter(|(_, c)| c.solid)
        .map(|(c, _)| c)
        .collect();
    let handle = world.bodies[craft.body].colliders()[0];
    let shape = world.colliders[handle].shape();
    let voxels = shape.as_voxels().expect("没有装甲时是格子外形");
    let have: BTreeSet<Cell3> = voxels
        .voxels()
        .filter(|v| !v.state.is_empty())
        .map(|v| [v.grid_coords.x, v.grid_coords.y, v.grid_coords.z])
        .collect();
    assert_eq!(have, solid, "碰撞外形 {at}");
}

#[test]
fn random_edits_match_a_full_rebuild() {
    let (mut breached, mut kept_water) = (0, 0);
    for seed in 1..=12 {
        let mut dice = Dice(seed);
        let mut world = World::new(1.0 / 120.0, Tune::default());
        let id = world.add(ship(), &Pose::REST).expect("放得下");
        check(&world, id, &[], "刚造好");
        for round in 0..60 {
            let holds = &mut world.crafts.get_mut(&id).expect("还在").holds;
            for h in holds.iter_mut() {
                h.flood = dice.roll(5) as f32 / 4.0;
            }
            let old = holds.clone();
            let many = if dice.roll(8) == 0 { 6 } else { 1 };
            let changes: Vec<_> = (0..many)
                .map(|_| {
                    let cell = [None, None, Some(HULL), Some(HULL), Some(CLOTH)];
                    (dice.cell([14, 9, 7]), cell[dice.roll(5) as usize])
                })
                .collect();
            if world.edit_many(id, &changes).is_err() || world.grid(id).is_none() {
                break;
            }
            check(&world, id, &old, &format!("种子 {seed} 第 {round} 次"));
            let holds = &world.crafts[&id].holds;
            breached += holds.iter().filter(|h| h.breached).count();
            kept_water += holds.iter().filter(|h| h.flood > 0.0).count();
        }
    }
    assert!(breached > 0 && kept_water > 0, "两条路都要走到");
}

#[test]
fn single_edits_match_batch_with_fixed_and_changed_bounds() {
    let mut single = World::new(1.0 / 120.0, Tune::default());
    let mut batch = World::new(1.0 / 120.0, Tune::default());
    let id = single.add(ship(), &Pose::REST).expect("放得下");
    let batch_id = batch.add(ship(), &Pose::REST).expect("放得下");
    let edits = [
        ([6, 2, 2], Some(HULL)),
        ([6, 2, 2], None),
        ([6, 2, 0], None),
        ([6, 2, 0], Some(HULL)),
        ([7, 0, 0], Some(HULL.with_physics(0.75, 0.5, true))),
        ([13, 2, 0], Some(HULL)),
        ([13, 2, 0], None),
        ([13, 2, 0], None),
    ];
    for (at, cell) in edits {
        let old = single.crafts[&id].holds.clone();
        let events = single.edit(id, at, cell).expect("单格编辑有效");
        let full_events = batch
            .edit_many(batch_id, &[(at, cell), (at, cell)])
            .expect("批量编辑有效");
        assert_eq!(events, full_events, "{at:?}");
        check(&single, id, &old, &format!("{at:?}"));
        let actual = &single.crafts[&id];
        let full = &batch.crafts[&batch_id];
        assert_eq!(actual.grid, full.grid);
        assert_eq!(actual.bounds, full.bounds);
        assert_eq!(actual.reach, full.reach);
        assert_eq!(actual.pieces, full.pieces);
        assert_eq!(actual.holds, full.holds);
        assert_eq!(actual.faces, full.faces);
        assert_eq!(actual.hydro_cells, full.hydro_cells);
    }
}
