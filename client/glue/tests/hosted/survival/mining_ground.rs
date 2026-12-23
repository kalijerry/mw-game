//! 生存挖掘的地面掉落与拾取：空包、部分容量、满包，以及走远不自动入包。
//! 400 ms 延迟的精确值客户端看不到，由 mw-actions 与联机挖掘测试核对。
use super::slabs::double_slab;
use crate::{world, World};
use mw_net_glue::{Stepper, Window};
use mw_play::RemoteCmd;
use mw_ui::slot_ops::{SlotOp, KIND_CLICK};
use mw_ui::slots::Region;
use mw_world::AIR;

const SLAB: &str = "plank_slab";

/// 地上掉落的总件数。
fn lying(b: &Stepper) -> u32 {
    b.game.loose_items().map(|d| d.count).sum()
}

fn give(b: &mut Stepper, key: &str, n: u32) {
    let want = b.count(key) + n;
    b.command(format!("/give {key} {n}"), |b| b.count(key) == want)
        .unwrap();
}

/// 背包全塞满；`free` 为 1 时第一格的半砖还差一块。
fn fill_bag(b: &mut Stepper, free: u32) {
    let mut slots = (b.inv.inv.len() + b.inv.pack.len()) as u32;
    if free > 0 {
        let max = b.items.max_stack(b.items.id(SLAB).unwrap());
        give(b, SLAB, max - free);
        slots -= 1;
    }
    give(b, "iron_pick", slots);
}

#[test]
fn survival_break_always_spawns_on_ground_for_empty_partial_and_full_bag() {
    for (label, free) in [("empty", None), ("partial", Some(1)), ("full", Some(0))] {
        let World {
            bench: mut b,
            dir: _,
            _tmp,
        } = world(2026);
        double_slab(&mut b, [1, 0, 0]);
        if let Some(n) = free {
            fill_bag(&mut b, n);
        }
        let before = b.count(SLAB);
        let at = b.at(1, 0, 0);
        b.aim([1.05, 0.5, 0.5]);
        b.dig([1, 0, 0]).unwrap();
        b.until("掉落出现", |b| b.game.loose_items().count() == 1)
            .unwrap();
        b.sync(at).unwrap();
        assert_eq!(b.game.block(at), Some(AIR), "{label}");
        assert_eq!(b.count(SLAB), before, "{label}: 破坏当时背包不增加");
        let (id, item, count, pos) = {
            let d = b.game.loose_items().next().unwrap();
            (d.id, d.item, d.count, d.pos)
        };
        assert_eq!(item, b.items.id(SLAB).unwrap().0, "{label}");
        assert_eq!(count, 2, "{label}: 双份半砖落在地面");
        assert_eq!(
            (pos[0], pos[2]),
            (at.x as f64 + 0.5, at.z as f64 + 0.5),
            "{label}"
        );
        assert!((pos[1] - (at.y as f64 + 0.5)).abs() < 0.15, "{label}");

        // 延迟期内不可拾取。
        let key = b.net.command(RemoteCmd::Pickup { drop_id: id }).unwrap();
        b.settle().unwrap();
        assert!(b.net.outcomes.remove(&key).unwrap().is_err(), "{label}");
        assert_eq!(b.count(SLAB), before, "{label}");

        match free {
            None => {
                b.beats_until("收进背包", 100, |b| {
                    b.count(SLAB) == before + 2 && lying(b) == 0
                })
                .unwrap();
            }
            Some(1) => {
                b.beats_until("部分容量收 1", 100, |b| {
                    b.count(SLAB) == before + 1 && lying(b) == 1
                })
                .unwrap();
                b.beats(30).unwrap();
                assert_eq!(b.count(SLAB), before + 1, "{label}");
                assert_eq!(b.game.loose_items().count(), 1, "{label}");
                assert_eq!(lying(&b), 1, "{label}: 余量留在原处");
            }
            Some(_) => {
                b.beats(30).unwrap();
                assert_eq!(b.count(SLAB), before, "{label}: 满包不入包");
                assert_eq!(lying(&b), 2, "{label}");
                // 把第一格拿到光标上腾出空间。
                let click = SlotOp {
                    region: Region::Player,
                    kind: KIND_CLICK,
                    slot: 0,
                    slot2: 0,
                    button: 0,
                    count: 0,
                };
                b.slots(Window::Inventory, &[click]).unwrap();
                b.beats_until("腾出空间后收齐", 100, |b| {
                    b.count(SLAB) == 2 && lying(b) == 0
                })
                .unwrap();
            }
        }
    }
}

#[test]
fn walking_away_leaves_the_drop_in_the_world_after_delay_expires() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set([3, -1, 0], "base:stone").unwrap();
    b.set([3, 0, 0], "base:dirt").unwrap();
    b.aim([3.05, 0.5, 0.5]);
    b.dig([3, 0, 0]).unwrap();
    b.until("掉落出现", |b| lying(b) == 1).unwrap();
    assert_eq!(b.count("dirt"), 0);
    // 冷却过去后玩家仍在远处，物品应留在世界里。
    b.beats(20).unwrap();
    assert_eq!(b.count("dirt"), 0, "远处到期后不得自动入包");
    assert_eq!(lying(b), 1);
}
