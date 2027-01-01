//! 动作经服务端执行：挖石头掉圆石并磨镐、同一堆只入账一次、背包点选。
//! 期望值由规则手算。拾取延迟本身客户端看不到，由 mw-actions 与联机挖掘测试核对。
use super::slabs::double_slab;
use crate::{world, World};
use mw_net_glue::{Stepper, Window};
use mw_play::RemoteCmd;
use mw_ui::slot_ops::{SlotOp, KIND_CLICK};
use mw_ui::slots::Region;
use mw_world::AIR;

/// 掉落带一点确定性初速从原方块里弹出来：刚看到时还在这一格里，高度只会往上。
pub(super) fn popped_from(pos: [f64; 3], at: mw_world::BlockPos) {
    let [x, y, z] = [at.x as f64, at.y as f64, at.z as f64];
    assert!(
        (x..=x + 1.0).contains(&pos[0]) && (z..=z + 1.0).contains(&pos[2]),
        "掉落在原方块位置：{pos:?}"
    );
    assert!((y + 0.35..=y + 1.0).contains(&pos[1]), "高度：{pos:?}");
}

/// 地上唯一一堆的（物品编号，件数，位置）。
fn only_drop(b: &Stepper) -> (u32, u32, [f64; 3]) {
    let drops: Vec<_> = b.game.loose_items().collect();
    assert_eq!(drops.len(), 1, "地上应当只有一堆");
    (drops[0].item, drops[0].count, drops[0].pos)
}

#[test]
fn breaking_stone_gives_cobble_wears_the_pick_and_removes_the_block() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set([2, 0, 0], "base:stone").unwrap();
    b.hold("wooden_pick", 1).unwrap();
    let pick = b.inv.held().unwrap();
    let worn = b.items.damage_tool(pick, 1).unwrap();
    let at = b.at(2, 0, 0);
    b.aim([2.05, 0.5, 0.5]);
    b.dig([2, 0, 0]).unwrap();
    b.until("掉落出现", |b| b.game.loose_items().count() == 1)
        .unwrap();
    b.until("镐磨损一点", |b| b.inv.held() == Some(worn))
        .unwrap();
    b.sync(at).unwrap();
    assert_eq!(b.game.block(at), Some(AIR));
    assert_eq!(b.count("cobble"), 0, "生存挖掘不直接进背包");
    assert_eq!(b.count("stone"), 0);
    let (item, count, pos) = only_drop(b);
    assert_eq!(item, b.items.id("cobble").unwrap().0);
    assert_eq!(count, 1);
    popped_from(pos, at);
}

/// 发一条拾取请求，返回结论的键。
fn ask_pickup(b: &mut Stepper, drop_id: u64) -> mw_net::PredictionId {
    b.net.command(RemoteCmd::Pickup { drop_id }).unwrap()
}

#[test]
fn a_drop_is_picked_up_once_even_when_requested_twice() {
    let World {
        bench: mut b,
        dir: _,
        _tmp,
    } = world(2026);
    // 两格外：在触达（2.5 米）内、自动拾取（1.8 米）外。
    double_slab(&mut b, [2, 0, 0]);
    b.aim([2.05, 0.5, 0.5]);
    b.dig([2, 0, 0]).unwrap();
    b.until("掉落出现", |b| b.game.loose_items().count() == 1)
        .unwrap();
    let id = b.game.loose_items().next().unwrap().id;
    // 冷却中：被拒绝，什么都不变。
    let early = ask_pickup(&mut b, id);
    b.settle().unwrap();
    assert!(b.net.outcomes.remove(&early).unwrap().is_err());
    assert_eq!(b.count("plank_slab"), 0);
    b.beats(22).unwrap();
    assert_eq!(b.count("plank_slab"), 0, "冷却过了但没进自动拾取半径");
    assert_eq!(b.game.loose_items().count(), 1);
    let first = ask_pickup(&mut b, id);
    let second = ask_pickup(&mut b, id);
    b.settle().unwrap();
    assert_eq!(b.net.outcomes.remove(&first), Some(Ok(())));
    assert!(b.net.outcomes.remove(&second).unwrap().is_err());
    b.beats(5).unwrap();
    b.until("同一堆只入账一次", |b| {
        b.count("plank_slab") == 2 && b.game.loose_items().count() == 0
    })
    .unwrap();
}

#[test]
fn inventory_click_moves_a_stack_to_the_cursor_and_back() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("dirt", 6).unwrap();
    let click = |slot| SlotOp {
        region: Region::Player,
        kind: KIND_CLICK,
        slot,
        slot2: 0,
        button: 0,
        count: 0,
    };
    b.slots(Window::Inventory, &[click(0)]).unwrap();
    b.until("整堆到光标上", |b| {
        b.inv.inv.get(0).is_none() && b.inv.cursor.0.map(|s| s.count) == Some(6)
    })
    .unwrap();
    b.slots(Window::Inventory, &[click(4)]).unwrap();
    let dirt = b.items.id("dirt").unwrap();
    b.until("放进第五格", |b| {
        b.inv.cursor.0.is_none() && b.inv.inv.get(4).map(|s| (s.item, s.count)) == Some((dirt, 6))
    })
    .unwrap();
}
