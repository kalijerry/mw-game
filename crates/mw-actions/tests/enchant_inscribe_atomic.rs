//! 铭刻台一次完整流程：历练不足零扣料拒绝，补足后预览、铭刻并按标价扣历练。

mod enchantkit;

use enchantkit::{put_slot, rig, FakeTerrain, ME};
use mw_actions::enchant::{preview_at, run_enchant, EnchantOp};
use mw_mod_player::commit;

#[test]
fn inscribe_rejects_without_xp_then_previews_and_charges_the_offer() {
    let (reg, mut players, _) = rig(0);
    let table_pos = [1, 64, 1];
    let mut terrain = FakeTerrain::default();
    terrain.put(table_pos, mw_sandbox::enchant::INSCRIPTION_TABLE);
    terrain.put([3, 64, 1], mw_sandbox::enchant::ARCHIVE_SHELF);

    put_slot(&mut players, &reg, 0, "iron_pick", 1);
    for (slot, mat) in [
        (1, "fiber"),
        (2, "quartz"),
        (3, "coal"),
        (4, "copper_ingot"),
    ] {
        put_slot(&mut players, &reg, slot, mat, 16);
    }
    let op = EnchantOp::Inscribe {
        table_pos,
        slot: 0,
        route_index: 0,
        world_seed: 2739,
    };

    // 历练不足时安全拒绝，零扣料、nonce 不变。
    assert!(run_enchant(&players, ME, &terrain, &op, None).is_err());
    let core = players.core(ME).unwrap();
    assert_eq!(core.active().inv.count(reg.id("fiber").unwrap()), 16);
    assert_eq!(core.progress.ench_nonce, 0);

    // 补充历练后预览并铭刻成功。
    let mut core = core.clone();
    core.progress.award_xp(200);
    players.insert(ME, core, 0);
    let (res, offers) = preview_at(&players, ME, &terrain, table_pos, 0, 2739).unwrap();
    assert_eq!(res.total_power, 3);
    assert!(!offers.is_empty());

    let out = run_enchant(&players, ME, &terrain, &op, None).unwrap();
    commit(&mut players, out.stage, 1);
    let core = players.core(ME).unwrap();
    let pick = core.active().inv.get(0).unwrap();
    assert_eq!(
        reg.entry(pick, "ench.v1").unwrap(),
        out.resulting_ench.unwrap()
    );
    assert_eq!(core.progress.ench_nonce, 1);
    assert_eq!(core.progress.xp, 200 - offers[0].xp_cost);
}
