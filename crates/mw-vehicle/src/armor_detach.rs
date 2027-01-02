//! 装甲脱离碎片拆分汇入 `World::settle` 与维修锤邻格法线刷新辅助。
use crate::armor_carry::carry_state;
use crate::armor_collider::ArmorColliderState;
use crate::cell::DIRS;
use crate::craft::CraftId;
use crate::grid::{step, Grid};
use crate::world::{Event, World};
use mw_armor::config::{ArmorBudgetConfig, ArmorTuning, DEFAULT_CELL_SIZE};
use mw_armor::dent::compute_offset_normal;
use mw_armor::state::{ArmorState, CellDamage};
use mw_armor::topology::{compile_topology, ArmorTopology};
use mw_armor::types::{CellInput, LocalCell};
use std::collections::BTreeSet;

/// 在维修锤敲击整形后同步刷新目标格与面内邻格的偏移单位法线（衔接 `rev-3693` 建议）。
pub(crate) fn refresh_neighbor_normals(
    cell: LocalCell,
    topo: &ArmorTopology,
    state: &mut ArmorState,
    tuning: &ArmorTuning,
) {
    let mut targets = BTreeSet::new();
    targets.insert(cell);
    if let Some(strip) = topo.strip_at(cell).and_then(|id| topo.strip(id)) {
        for ax in 0..3 {
            if strip.plate_normal[ax] != 0 {
                continue;
            }
            for step_v in [-1_i32, 1_i32] {
                if let Some(coord) = cell[ax].checked_add(step_v) {
                    let mut nb = cell;
                    nb[ax] = coord;
                    if topo.strip_at(nb).is_some() {
                        targets.insert(nb);
                    }
                }
            }
        }
    }
    for target in targets {
        let Some(strip) = topo.strip_at(target).and_then(|id| topo.strip(id)) else {
            continue;
        };
        let base = [
            f32::from(strip.plate_normal[0]),
            f32::from(strip.plate_normal[1]),
            f32::from(strip.plate_normal[2]),
        ];
        let np =
            compute_offset_normal(target, strip.plate_normal, DEFAULT_CELL_SIZE, state, tuning);
        let diff = (np[0] - base[0])
            .abs()
            .max((np[1] - base[1]).abs())
            .max((np[2] - base[2]).abs());
        let next_normal = if diff > 1e-6 { np } else { [0.0, 0.0, 0.0] };
        match state.cell_damage(target).copied() {
            Some(mut dmg) if dmg.normal_offset != next_normal => {
                dmg.normal_offset = next_normal;
                state.set_cell_damage(target, dmg);
            }
            None if next_normal != [0.0, 0.0, 0.0] => {
                state.set_cell_damage(
                    target,
                    CellDamage {
                        dent_q: 0,
                        strain_q: 0,
                        normal_offset: next_normal,
                    },
                );
            }
            _ => {}
        }
    }
}

/// 将 `mw-armor` 脱离出的结构碎片从主载具拆离并汇入既有 `World::settle` / `Event::Split`。
pub(crate) fn apply_detached_fragments(
    world: &mut World,
    id: CraftId,
    fragments: Vec<Vec<LocalCell>>,
    events: &mut Vec<Event>,
) {
    if fragments.is_empty() {
        return;
    }
    let Some(craft) = world.crafts.get_mut(&id) else {
        return;
    };
    let (pose, at, turn) = {
        let b = &world.bodies[craft.body];
        let (p, q) = (b.translation(), *b.rotation());
        let v = b.linvel() + b.angvel().cross(p - b.center_of_mass());
        let w = b.angvel();
        let pose = mw_motion::Pose {
            at: [f64::from(p.x), f64::from(p.y), f64::from(p.z)],
            turn: mw_motion::Quat([q.x, q.y, q.z, q.w].map(f64::from)),
            velocity: [f64::from(v.x), f64::from(v.y), f64::from(v.z)],
            spin: [f64::from(w.x), f64::from(w.y), f64::from(w.z)],
        };
        (pose, p, q)
    };
    // 装甲条带之间断开不等于整块掉下来：还靠别的方块连着的留在车上。
    let severed: BTreeSet<(LocalCell, LocalCell)> =
        craft.armor.as_ref().map_or_else(BTreeSet::new, |a| {
            let seams = a.state.severed_seams().iter();
            let edges = seams.filter_map(|&id| a.topology.seam(id));
            edges.map(|e| (e.cell_a, e.cell_b)).collect()
        });
    let fragments: Vec<_> = fragments
        .into_iter()
        .filter(|cells| !held_on(&craft.grid, cells, &severed))
        .collect();
    if fragments.is_empty() {
        return;
    }
    let mut detached_set = BTreeSet::new();
    let mut frag_grids = Vec::with_capacity(fragments.len());
    for cells in fragments {
        let mut entries = Vec::with_capacity(cells.len());
        for c in cells {
            detached_set.insert(c);
            if let Some(cell) = craft.grid.remove(c) {
                entries.push((c, cell));
            }
        }
        if !entries.is_empty() {
            frag_grids.push(Grid::from_cells(entries));
        }
    }
    prune_craft_armor(craft, &detached_set);
    world.settle(id, false, events);

    for fg in frag_grids {
        for part in fg.split() {
            if part.is_body() {
                let into = world.insert(part, &pose, false);
                events.push(Event::Split { from: id, into });
            } else {
                for (cell, was) in part.iter() {
                    let wp = at + turn * crate::skin::point(crate::grid::mid(cell));
                    events.push(Event::CellBroken {
                        craft: id,
                        cell,
                        was: *was,
                        at: wp.into(),
                    });
                }
            }
        }
    }
}

/// 碎片里有没有哪一格还贴着碎片外的方块（裂开的接缝两侧不算）。
fn held_on(grid: &Grid, cells: &[LocalCell], severed: &BTreeSet<(LocalCell, LocalCell)>) -> bool {
    let inside: BTreeSet<LocalCell> = cells.iter().copied().collect();
    cells.iter().any(|&c| {
        DIRS.iter().any(|&d| {
            let n = step(c, d);
            !inside.contains(&n)
                && grid.get(n).is_some()
                && !severed.contains(&(c.min(n), c.max(n)))
        })
    })
}

fn prune_craft_armor(craft: &mut crate::craft::Craft, detached: &BTreeSet<LocalCell>) {
    let Some(armor) = craft.armor.as_mut() else {
        return;
    };
    let surviving: Vec<CellInput> = armor
        .inputs
        .iter()
        .filter(|ci| !detached.contains(&ci.cell) && craft.grid.get(ci.cell).is_some())
        .cloned()
        .collect();
    if surviving.is_empty() {
        craft.armor = None;
        return;
    }
    let budget: ArmorBudgetConfig = armor.budget;
    if let Ok(new_topo) = compile_topology(&surviving, &budget) {
        let new_state = carry_state(&armor.topology, &armor.state, &new_topo);
        let sev_count = new_state.severed_seam_count();
        if new_topo.strip_at(armor.root_cell).is_none() {
            armor.root_cell = surviving[0].cell;
        }
        armor.inputs = surviving;
        armor.topology = new_topo;
        armor.state = new_state;
        armor.last_severed_count = sev_count;
        armor.collider_state = ArmorColliderState::default();
        armor
            .collider_state
            .sync_if_needed(&armor.state, &armor.topology, &armor.tuning);
    }
}
