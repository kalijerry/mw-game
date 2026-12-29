//! 共享操作辅助函数与跨线程/中途存读档回放一致性测试。
mod basekit;

use basekit::terrain::{CHEST, STONE};
use basekit::*;
use mw_actions::enchant::{furnace_delta_xp, inv_counts, XpTracker};
use mw_actions::{
    face_neighbor, inv_kind, Action, ContainerOp, InvOp, GRID_CLEAR_KIND, LAST_POCKET_MOVE,
};
use mw_items::{ItemStack, PlayerInv};
use mw_mod_containers::Containers;
use mw_mod_player::InvKind;
use mw_world::Coord;
use std::collections::BTreeMap;

#[test]
fn shared_constants_and_mappings_match_contract() {
    assert_eq!(LAST_POCKET_MOVE, 6);
    assert_eq!(GRID_CLEAR_KIND, 7);
    assert_eq!(inv_kind(0), Some(InvKind::Click));
    assert_eq!(inv_kind(1), Some(InvKind::Drag));
    assert_eq!(inv_kind(2), Some(InvKind::QuickMove));
    assert_eq!(inv_kind(3), Some(InvKind::Select));
    assert_eq!(inv_kind(4), Some(InvKind::Section));
    assert_eq!(inv_kind(5), Some(InvKind::Sort));
    assert_eq!(inv_kind(6), Some(InvKind::Lock));
    assert_eq!(inv_kind(7), Some(InvKind::GridClear));
    assert_eq!(inv_kind(8), Some(InvKind::Place));
    assert_eq!(inv_kind(9), Some(InvKind::SwapHands));
    assert_eq!(inv_kind(10), Some(InvKind::PackConfig));
    assert_eq!(inv_kind(11), None);

    let p = [1, 2, 3];
    assert_eq!(face_neighbor(p, 0), Some([2, 2, 3]));
    assert_eq!(face_neighbor(p, 1), Some([0, 2, 3]));
    assert_eq!(face_neighbor(p, 2), Some([1, 3, 3]));
    assert_eq!(face_neighbor(p, 3), Some([1, 1, 3]));
    assert_eq!(face_neighbor(p, 4), Some([1, 2, 4]));
    assert_eq!(face_neighbor(p, 5), Some([1, 2, 2]));
    assert_eq!(face_neighbor(p, 6), None);
    assert_eq!(face_neighbor([Coord::MAX, 0, 0], 0), None);
    assert_eq!(face_neighbor([Coord::MIN, 0, 0], 1), None);
}

#[test]
fn shared_xp_helpers_track_furnace_and_first_craft_diffs() {
    let w = World::new();
    let mut inv = PlayerInv::new();
    let pick = w.reg.id("pick_stone").unwrap();
    let dirt = w.reg.id("dirt").unwrap();
    inv.inv.set(0, Some(ItemStack::new(dirt, 4)));
    inv.cursor.0 = Some(ItemStack::new(pick, 1));
    let counts = inv_counts(&inv, &w.reg);
    assert_eq!(counts.get("dirt"), Some(&4));
    assert_eq!(counts.get("pick_stone"), Some(&1));

    let before_furnace = ("iron_ingot".to_owned(), 5u32);
    let after_furnace = ("iron_ingot".to_owned(), 2u32);
    assert_eq!(
        furnace_delta_xp(Some(&before_furnace), Some(&after_furnace)),
        6
    );
    assert_eq!(furnace_delta_xp(Some(&before_furnace), None), 10);
    assert_eq!(furnace_delta_xp(None, Some(&after_furnace)), 0);
    assert_eq!(
        furnace_delta_xp(Some(&after_furnace), Some(&before_furnace)),
        0
    );

    let mut xp = XpTracker::default();
    let empty = BTreeMap::new();
    let first = xp.claim_first_craft_diff(ME, &empty, &counts, &w.reg);
    assert!(first > 0);
    assert_eq!(xp.claim_first_craft_diff(ME, &empty, &counts, &w.reg), 0);
}

fn replay(reload_midway: bool) -> String {
    let mut w = World::new();
    w.join(ME, &[("pick_stone", 1), ("dirt", 4)]);
    w.put_block(AHEAD, STONE);
    let box_pos = [0, 65, -2];
    w.put_block(box_pos, CHEST);
    w.put_chest(box_pos, &[("cobble", 3)]);

    let ops = [
        Action::Inv(InvOp {
            kind: 3,
            slot: 0,
            slot2: 0,
            button: 0,
        }),
        Action::Break {
            pos: AHEAD,
            face: 3,
        },
        Action::Container {
            pos: box_pos,
            op: ContainerOp {
                kind: 0,
                slot: 0,
                count: 2,
            },
        },
        Action::Inv(InvOp {
            kind: GRID_CLEAR_KIND,
            slot: 0,
            slot2: 0,
            button: 0,
        }),
    ];

    for (i, action) in ops.into_iter().enumerate() {
        let req = w.request(ME, action);
        let _ = w.exec(&req);
        if reload_midway && i == 1 {
            let chest_bytes = w.chests.encode().unwrap();
            w.chests = Containers::decode(&chest_bytes, w.reg.clone()).unwrap();
        }
    }
    let chest_slots: Vec<_> = w
        .chests
        .iter()
        .map(|(p, c)| {
            let slots: Vec<_> = c
                .slots()
                .iter()
                .filter_map(|s| s.map(|x| (w.reg.get(x.item).key.clone(), x.count)))
                .collect();
            (*p, slots)
        })
        .collect();
    format!(
        "{:?}|{:?}|{}|{}|{}|{:?}|{:?}",
        w.terrain.blocks,
        ["cobble", "dirt", "stone", "chest", "pick_stone", "axe"]
            .iter()
            .map(|i| w.total(i))
            .collect::<Vec<_>>(),
        w.players.rev(ME),
        w.drops.rev(),
        w.terrain.state.placements,
        chest_slots,
        w.players.core(ME).map(|c| c.active().selected),
    )
}

#[test]
fn replay_matches_across_1_2_4_8_threads_and_midway_reload() {
    let baseline = replay(false);
    assert_eq!(replay(true), baseline);
    for threads in [1usize, 2, 4, 8] {
        let handles: Vec<_> = (0..threads)
            .map(|i| std::thread::spawn(move || replay(i % 2 == 1)))
            .collect();
        for h in handles {
            assert_eq!(h.join().unwrap(), baseline);
        }
    }
}

#[test]
fn shared_life_tags_and_resonance_bounds_match_contract() {
    use mw_actions::enchant::{
        resonance_bounds, resonance_cube_cells, SCAN_CELL_COUNT, SCAN_DY_MAX, SCAN_DY_MIN,
        SCAN_RADIUS_XZ,
    };
    use mw_actions::life::{LifeKind, TAG_DAMAGE, TAG_DIE, TAG_DOOR, TAG_EAT, TAG_SLEEP, TAG_TICK};

    assert_eq!(LifeKind::Door.tag(), TAG_DOOR);
    assert_eq!(TAG_DOOR, 11);
    assert_eq!(LifeKind::Sleep.tag(), TAG_SLEEP);
    assert_eq!(TAG_SLEEP, 12);
    assert_eq!(LifeKind::Die.tag(), TAG_DIE);
    assert_eq!(TAG_DIE, 13);
    assert_eq!(LifeKind::Eat.tag(), TAG_EAT);
    assert_eq!(TAG_EAT, 14);
    assert_eq!(LifeKind::Damage.tag(), TAG_DAMAGE);
    assert_eq!(TAG_DAMAGE, 15);
    assert_eq!(LifeKind::Tick.tag(), TAG_TICK);
    assert_eq!(TAG_TICK, 16);

    let origin = [10, 64, -5];
    let (lo, hi) = resonance_bounds(origin);
    assert_eq!(lo, [6, 63, -9]);
    assert_eq!(hi, [14, 66, -1]);
    let cells: Vec<_> = resonance_cube_cells(origin).collect();
    assert_eq!(cells.len(), SCAN_CELL_COUNT + 1);
    assert!(cells.contains(&origin));
    assert_eq!(cells.first().copied(), Some(lo));
    assert_eq!(cells.last().copied(), Some(hi));
    for c in &cells {
        assert!((lo[0]..=hi[0]).contains(&c[0]));
        assert!((lo[1]..=hi[1]).contains(&c[1]));
        assert!((lo[2]..=hi[2]).contains(&c[2]));
    }
    assert_eq!(
        (2 * SCAN_RADIUS_XZ + 1) * (2 * SCAN_RADIUS_XZ + 1) * (SCAN_DY_MAX - SCAN_DY_MIN + 1),
        (SCAN_CELL_COUNT + 1) as i32
    );

    // 极值坐标下不溢出、不 panic，且落在饱和包围盒内。
    let (max_lo, max_hi) = resonance_bounds([Coord::MAX, Coord::MAX, Coord::MAX]);
    assert_eq!(max_hi, [Coord::MAX, Coord::MAX, Coord::MAX]);
    assert!(resonance_cube_cells([Coord::MAX, Coord::MAX, Coord::MAX])
        .all(|c| (max_lo[0]..=max_hi[0]).contains(&c[0])));
    let (min_lo, min_hi) = resonance_bounds([Coord::MIN, Coord::MIN, Coord::MIN]);
    assert_eq!(min_lo, [Coord::MIN, Coord::MIN, Coord::MIN]);
    assert!(resonance_cube_cells([Coord::MIN, Coord::MIN, Coord::MIN])
        .all(|c| (min_lo[0]..=min_hi[0]).contains(&c[0])));
    assert_eq!(
        resonance_cube_cells([Coord::MAX, 0, 0]).count(),
        ((SCAN_RADIUS_XZ + 1) * (2 * SCAN_RADIUS_XZ + 1) * (SCAN_DY_MAX - SCAN_DY_MIN + 1))
            as usize
    );
    assert_eq!(
        resonance_cube_cells([Coord::MIN, 0, 0]).count(),
        ((SCAN_RADIUS_XZ + 1) * (2 * SCAN_RADIUS_XZ + 1) * (SCAN_DY_MAX - SCAN_DY_MIN + 1))
            as usize
    );
}
