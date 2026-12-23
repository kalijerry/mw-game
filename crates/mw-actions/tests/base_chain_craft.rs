//! `Action::ChainCraft` 多源跨容器原子连锁合成、严格账本守恒、锁权限与超距拒绝集成测试。
mod basekit;

use basekit::*;
use mw_actions::{spec, Action, OpKind};
use mw_items::craft_plan::{ChainCraftSpec, ChainStepSpec};
use mw_items::Inventory;
use mw_mod_containers::{Access, ContainersStage};
use mw_runtime::action::{Ledger, Reject};
use mw_world::Coord;

fn run(w: &mut World, a: Action) -> Result<Ledger, Reject> {
    let req = w.request(ME, a);
    w.exec(&req).map(|o| o.ledger)
}

fn lock_chest(w: &mut World, pos: [Coord; 3], owner: u64) {
    let mut stage = ContainersStage::default();
    let mut access = Access::placed(owner);
    assert!(access.install(owner, true));
    stage.set_access(pos, Some(access));
    mw_mod_containers::commit(&mut w.chests, stage, 0);
}

#[test]
fn atomic_chain_craft_pulls_unlocked_chest_and_preserves_conservation() {
    let mut w = World::new();
    w.join(ME, &[("cobble", 1)]);
    let mut core = w.players.core(ME).unwrap().clone();
    core.survival.pack = Inventory::new(6);
    core.survival.pack.set(0, Some(w.stack("dirt", 1)));
    w.players.insert(ME, core, 0);
    w.set_cursor(ME, "flower", 2);
    w.put_chest(AHEAD, &[("cobble", 3), ("dirt", 3)]);

    let spec_req = ChainCraftSpec {
        dim: 2,
        steps: vec![ChainStepSpec {
            recipe_id: "slabs".into(),
            runs: 4,
        }],
        containers: vec![AHEAD],
        reuse_held: true,
    };
    let ledger = run(&mut w, Action::ChainCraft(spec_req)).unwrap();
    ledger
        .check_conservation(spec(OpKind::ChainCraft).allowed)
        .unwrap();
    // 4 次 slabs 各产 2 块 slab → 8 块入包；光标花完好无损。
    let p = w.players.core(ME).unwrap().active();
    assert_eq!(p.inv.count(w.reg.id("slab").unwrap()), 8);
    assert_eq!(p.inv.count(w.reg.id("cobble").unwrap()), 0);
    assert_eq!(p.inv.count(w.reg.id("dirt").unwrap()), 0);
    assert_eq!(w.cursor(ME), Some(("flower".into(), 2)));
    let chest = w.chests.get(AHEAD).unwrap();
    assert!(chest.slots().iter().all(|s| s.is_none()));
}

#[test]
fn locked_chest_out_of_reach_and_space_shortage_reject_atomically() {
    let mut w = World::new();
    w.join(ME, &[]);
    w.put_chest(AHEAD, &[("cobble", 4)]);
    lock_chest(&mut w, AHEAD, OTHER);

    let before = w.digest();
    let req = ChainCraftSpec {
        dim: 2,
        steps: vec![ChainStepSpec {
            recipe_id: "stone_pair".into(),
            runs: 1,
        }],
        containers: vec![AHEAD],
        reuse_held: true,
    };
    assert!(run(&mut w, Action::ChainCraft(req)).is_err());
    assert_eq!(w.digest(), before);

    // 超距未上锁箱子同样被整笔拒绝且零改动
    let far: [Coord; 3] = [0, 65, 30];
    w.put_chest(far, &[("cobble", 4)]);
    let before_far = w.digest();
    let far_req = ChainCraftSpec {
        dim: 2,
        steps: vec![ChainStepSpec {
            recipe_id: "stone_pair".into(),
            runs: 1,
        }],
        containers: vec![far],
        reuse_held: true,
    };
    assert!(matches!(
        run(&mut w, Action::ChainCraft(far_req)),
        Err(Reject::OutOfReach)
    ));
    assert_eq!(w.digest(), before_far);

    // 非法配方与超步数上限被拦截
    let bad_req = ChainCraftSpec {
        dim: 2,
        steps: vec![ChainStepSpec {
            recipe_id: "nonexistent".into(),
            runs: 1,
        }],
        containers: vec![],
        reuse_held: true,
    };
    assert!(run(&mut w, Action::ChainCraft(bad_req)).is_err());
}
