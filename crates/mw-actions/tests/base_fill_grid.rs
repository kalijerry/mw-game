//! `Action::FillGrid` 跨玩家背包 + 行囊 + 邻近箱子原子填料与严格守恒集成测试。
mod basekit;

use basekit::*;
use mw_actions::{spec, Action, OpKind};
use mw_items::fill_plan::FillMode;
use mw_items::Inventory;
use mw_mod_containers::{Access, ContainersStage};
use mw_runtime::action::{Ledger, Reject};
use mw_world::Coord;
use std::collections::BTreeMap;

fn run(w: &mut World, a: Action) -> Result<Ledger, Reject> {
    let req = w.request(ME, a);
    w.exec(&req).map(|o| o.ledger)
}

fn total_items(w: &World, boxes: &[[Coord; 3]]) -> BTreeMap<String, u64> {
    let mut out = BTreeMap::new();
    let core = w.players.core(ME).unwrap();
    let p = core.active();
    let mut add = |slots: &[Option<mw_items::ItemStack>]| {
        for s in slots.iter().flatten() {
            let k = w.reg.get(s.item).key.clone();
            *out.entry(k).or_insert(0) += u64::from(s.count);
        }
    };
    add(p.inv.slots());
    add(p.pack.slots());
    add(p.off.slots());
    add(p.grid.slots());
    add(&[p.cursor.0]);
    for &pos in boxes {
        if let Some(ch) = w.chests.get(pos) {
            add(ch.slots());
        }
    }
    out
}

fn lock_chest(w: &mut World, pos: [Coord; 3], owner: u64) {
    let mut stage = ContainersStage::default();
    let mut access = Access::placed(owner);
    assert!(access.install(owner, true));
    stage.set_access(pos, Some(access));
    mw_mod_containers::commit(&mut w.chests, stage, 0);
}

#[test]
fn atomic_fill_across_inv_pack_and_unlocked_chest_is_strictly_conserved() {
    let mut w = World::new();
    w.join(ME, &[("cobble", 1)]);
    // 行囊放 1 块泥土，光标拿着花（不能丢失或阻止填料）
    let mut core = w.players.core(ME).unwrap().clone();
    core.survival.pack = Inventory::new(6);
    core.survival.pack.set(0, Some(w.stack("dirt", 1)));
    w.players.insert(ME, core, 0);
    w.set_cursor(ME, "flower", 3);
    // 可达邻近未上锁箱子放 3 块圆石 + 3 块泥土
    w.put_chest(AHEAD, &[("cobble", 3), ("dirt", 3)]);

    let before = total_items(&w, &[AHEAD]);
    let ledger = run(
        &mut w,
        Action::FillGrid {
            recipe_id: "slabs".into(),
            dim: 2,
            mode: FillMode::MaxBatch,
            containers: vec![AHEAD],
        },
    )
    .unwrap();
    // 严格零增发零销毁：allowed 为空切片
    assert!(spec(OpKind::FillGrid).allowed.is_empty());
    ledger
        .check_conservation(spec(OpKind::FillGrid).allowed)
        .unwrap();
    assert_eq!(total_items(&w, &[AHEAD]), before);
    // 光标上的花毫发无损
    assert_eq!(w.cursor(ME), Some(("flower".into(), 3)));
    // 合成格恰好填入 4 批（0 格 4 泥土、1 格 4 圆石）
    let grid = &w.players.core(ME).unwrap().active().grid;
    assert_eq!(grid.get(0).map(|s| s.count), Some(4));
    assert_eq!(grid.get(1).map(|s| s.count), Some(4));
}

#[test]
fn locked_other_chest_or_out_of_reach_chest_is_rejected_without_mutation() {
    let mut w = World::new();
    w.join(ME, &[]);
    w.put_chest(AHEAD, &[("cobble", 4)]);
    lock_chest(&mut w, AHEAD, OTHER);

    let before = w.digest();
    let err = run(
        &mut w,
        Action::FillGrid {
            recipe_id: "stone_pair".into(),
            dim: 2,
            mode: FillMode::Once,
            containers: vec![AHEAD],
        },
    );
    assert!(err.is_err());
    assert_eq!(w.digest(), before);

    // 超距未上锁箱子同样被拒绝且零改动
    let far: [Coord; 3] = [0, 65, 30];
    w.put_chest(far, &[("cobble", 4)]);
    let before_far = w.digest();
    let err_far = run(
        &mut w,
        Action::FillGrid {
            recipe_id: "stone_pair".into(),
            dim: 2,
            mode: FillMode::Once,
            containers: vec![far],
        },
    );
    assert!(matches!(err_far, Err(Reject::OutOfReach)));
    assert_eq!(w.digest(), before_far);
}
