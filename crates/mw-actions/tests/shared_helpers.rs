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
