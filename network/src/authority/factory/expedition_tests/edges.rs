//! 世界泵异常边界集成测试：目的罐堵塞、泵被拆、工程格被占、闸门两侧有人、并发交料幂等、断线重连一致。

use super::{at, read_receipt, District};
use mw_factory_host::WorldAccess;
use mw_packs::expedition as exp;
use mw_packs::expedition::map::{self, DEPOT_AT, LAMPS, LAMP_OFF, LAMP_ON, PUMP_AT};
use mw_packs::expedition::rules::{DRAINAGE, DRY_ML, FLOODED_ML, LIGHTING};
use mw_world::{BlockPos, AIR};
use std::collections::BTreeMap;

fn light_and_repair(d: &mut District) {
    d.deliver(exp::DEPOT_ID, DEPOT_AT, &LIGHTING);
    d.run(5);
    assert!(LAMPS.iter().all(|&l| d.name(l) == LAMP_ON));
    d.deliver(exp::PUMP_ID, PUMP_AT, &DRAINAGE);
    d.run(5);
}

#[test]
fn output_tank_full_pauses_pumping_without_energy_waste_or_premature_open() {
    let mut d = District::open();
    light_and_repair(&mut d);
    let before = d.pump_view().unwrap();
    assert!(before.water_l < FLOODED_ML / 1000);

    d.cmd_as(exp::PUMP_ID, 1, "output_free", PUMP_AT, "0")
        .unwrap();
    d.run(20);
    let blocked = d.pump_view().unwrap();
    assert_eq!(blocked.water_l, before.water_l, "满罐时水位不应继续下降");
    assert_eq!(
        blocked.pump_energy, before.pump_energy,
        "满罐时不应继续耗能"
    );
    assert_eq!(blocked.stop_reason, exp::StopReason::TankFull);
    assert!(!d.passage_open(), "满罐时不得提前开闸");

    // 排出端恢复后继续抽水并正常开闸。
    d.cmd_as(exp::PUMP_ID, 1, "output_free", PUMP_AT, "inf")
        .unwrap();
    d.run(120);
    assert!(d.passage_open(), "恢复排出空间后应完成排水并开闸");
    assert_eq!(d.pump_view().unwrap().state, exp::PumpState::Open);
}

#[test]
fn removing_pump_discards_pending_requests_without_clearing_gate() {
    let mut d = District::open();
    light_and_repair(&mut d);
    assert!(d.pump_view().is_some());

    // 拆除泵站方块并推进地形，站点应安全退出且不破坏未排干的水闸。
    d.set_block(PUMP_AT, "base:air");
    d.run(30);
    assert!(d.pump_view().is_none(), "泵被拆后站点应退出");
    assert!(
        map::passage()
            .into_iter()
            .all(|(p, want)| d.name(p) == want),
        "泵被拆后不得误清水闸或积水"
    );
}

#[test]
fn occupied_engineering_cells_are_preserved_and_wait_for_clearance() {
    let mut d = District::open();

    // 1) 灯头格被玩家方块占用：不覆盖玩家方块，等腾出后再点亮。
    d.set_block(LAMPS[0], "base:stone");
    d.deliver(exp::DEPOT_ID, DEPOT_AT, &LIGHTING);
    d.run(5);
    assert_eq!(d.name(LAMPS[0]), "base:stone", "不得覆盖占位方块");
    assert!(LAMPS[1..].iter().all(|&l| d.name(l) == LAMP_ON));
    assert!(!d.depot_view().unwrap().lit);
    d.set_block(LAMPS[0], LAMP_OFF);
    d.run(4);
    assert_eq!(d.name(LAMPS[0]), LAMP_ON);
    assert!(d.depot_view().unwrap().lit);

    // 2) 水闸格被玩家方块占用：不覆盖、不提前置为 Open，移除占位后完成开通。
    let blocked_cell = [map::WALL_X, map::GROUND + 1, 0];
    d.set_block(blocked_cell, "base:stone");
    d.deliver(exp::PUMP_ID, PUMP_AT, &DRAINAGE);
    d.run(120);
    assert_eq!(d.name(blocked_cell), "base:stone", "不得覆盖占位水闸格");
    assert_eq!(d.pump_view().unwrap().state, exp::PumpState::Opening);
    for (p, _) in map::passage() {
        if p != blocked_cell {
            assert_eq!(d.name(p), "base:air");
        }
    }
    d.set_block(blocked_cell, "base:air");
    d.run(5);
    assert!(d.passage_open());
    assert_eq!(d.pump_view().unwrap().state, exp::PumpState::Open);
}

struct MockWorld {
    cells: BTreeMap<BlockPos, String>,
    writes: Vec<(BlockPos, String)>,
}

impl WorldAccess for MockWorld {
    fn block_name(&self, pos: BlockPos) -> Option<String> {
        self.cells.get(&pos).cloned()
    }
    fn set_block(&mut self, pos: BlockPos, name: &str) -> bool {
        self.writes.push((pos, name.to_owned()));
        self.cells.insert(pos, name.to_owned());
        true
    }
}

#[test]
fn world_pump_rejects_write_when_block_changed_after_read() {
    // 模拟读完（看到 LAMP_OFF、排出带 expect=LAMP_OFF 的写请求）后、执行写之前被玩家换成 stone。
    let mut d = District::open();
    d.deliver(exp::DEPOT_ID, DEPOT_AT, &LIGHTING);
    let mut access = MockWorld {
        cells: LAMPS
            .iter()
            .map(|&l| (at(l), LAMP_OFF.to_owned()))
            .collect(),
        writes: Vec::new(),
    };
    let sites = d.host.state_mut().sites.as_mut().unwrap();
    sites.advance(1000).unwrap();
    assert_eq!(
        sites.pump_world::<exp::DepotView>(exp::DEPOT_ID, &mut access),
        1
    );
    assert!(access.writes.is_empty(), "第一轮只读出灯头状态并排队写请求");

    // 读后写前：LAMPS[0] 被玩家方块替换。
    access.cells.insert(at(LAMPS[0]), "base:stone".to_owned());
    assert_eq!(
        sites.pump_world::<exp::DepotView>(exp::DEPOT_ID, &mut access),
        4
    );
    assert_eq!(
        access.block_name(at(LAMPS[0])).as_deref(),
        Some("base:stone"),
        "expect 不符时世界泵不得覆写占位方块"
    );
    assert!(access.writes.iter().all(|(p, _)| *p != at(LAMPS[0])));
    for &lamp in &LAMPS[1..] {
        assert_eq!(access.block_name(at(lamp)).as_deref(), Some(LAMP_ON));
    }
    assert!(!d.depot_view().unwrap().lit);
}

#[test]
fn concurrent_offers_are_idempotent_and_gate_stays_safe_for_both_sides() {
    let mut d = District::open();
    // 闸门两侧地面与下方垫层在开闸前后保持完整。
    let west = [map::WALL_X - 2, map::GROUND, 0];
    let east = [map::WALL_X + 2, map::GROUND, 0];
    let under = [map::WALL_X, map::GROUND - 1, 0];
    let (west_b, east_b, under_b) = (d.name(west), d.name(east), d.name(under));

    // 两名玩家并发超额交料到登记台，并重放同一请求号。
    let r1 = read_receipt(
        &d.cmd_as(exp::DEPOT_ID, 1, "offer", DEPOT_AT, "gear 4 101")
            .unwrap(),
    );
    assert_eq!((r1.0, r1.1, r1.2, r1.3), (3, 1, false, false));
    let r1_dup = read_receipt(
        &d.cmd_as(exp::DEPOT_ID, 1, "offer", DEPOT_AT, "gear 4 101")
            .unwrap(),
    );
    assert_eq!((r1_dup.0, r1_dup.1, r1_dup.3, r1_dup.4), (0, 0, true, r1.4));

    let r2 = read_receipt(
        &d.cmd_as(exp::DEPOT_ID, 2, "offer", DEPOT_AT, "cable 4 201")
            .unwrap(),
    );
    assert_eq!((r2.0, r2.1, r2.2), (4, 0, false));
    let r3 = read_receipt(
        &d.cmd_as(exp::DEPOT_ID, 2, "offer", DEPOT_AT, "circuit 1 202")
            .unwrap(),
    );
    assert_eq!((r3.0, r3.1, r3.2), (1, 0, true));

    // 竣工后再交不吞物资。
    let late = read_receipt(
        &d.cmd_as(exp::DEPOT_ID, 2, "offer", DEPOT_AT, "gear 2 203")
            .unwrap(),
    );
    assert_eq!((late.0, late.1, late.2), (0, 2, false));
    let depot = d.depot_view().unwrap();
    assert!(depot.completed_once);
    assert_eq!(depot.contributions.get(&1), Some(&3));
    assert_eq!(depot.contributions.get(&2), Some(&5));

    // 泵站排水与货梯单并发交料幂等。
    let p1 = read_receipt(
        &d.cmd_as(exp::PUMP_ID, 1, "offer", PUMP_AT, "iron_plate 2 301")
            .unwrap(),
    );
    let p2 = read_receipt(
        &d.cmd_as(exp::PUMP_ID, 2, "offer", PUMP_AT, "iron_plate 3 401")
            .unwrap(),
    );
    let p2_dup = read_receipt(
        &d.cmd_as(exp::PUMP_ID, 2, "offer", PUMP_AT, "iron_plate 3 401")
            .unwrap(),
    );
    assert_eq!((p1.0, p1.1), (2, 0));
    assert_eq!((p2.0, p2.1), (2, 1));
    assert_eq!((p2_dup.0, p2_dup.1, p2_dup.3), (0, 0, true));
    let _ = read_receipt(
        &d.cmd_as(exp::PUMP_ID, 1, "offer", PUMP_AT, "gear 2 302")
            .unwrap(),
    );
    let p_done = read_receipt(
        &d.cmd_as(exp::PUMP_ID, 2, "offer", PUMP_AT, "wire 4 402")
            .unwrap(),
    );
    assert!(p_done.2, "泵站排水单应在最后一件交齐时竣工");
    let l1 = read_receipt(
        &d.cmd_as(exp::PUMP_ID, 1, "lift_offer", PUMP_AT, "iron_plate 7 501")
            .unwrap(),
    );
    let l1_dup = read_receipt(
        &d.cmd_as(exp::PUMP_ID, 1, "lift_offer", PUMP_AT, "iron_plate 7 501")
            .unwrap(),
    );
    assert_eq!((l1.0, l1.1), (4, 3));
    assert_eq!((l1_dup.0, l1_dup.1, l1_dup.3), (0, 0, true));

    d.run(120);
    assert!(d.passage_open());
    assert_eq!(d.name(west), west_b, "闸门西侧地面不应受影响");
    assert_eq!(d.name(east), east_b, "闸门东侧地面不应受影响");
    assert_eq!(d.name(under), under_b, "闸门下方垫层不应受影响");
}

#[test]
fn reconnect_preserves_water_level_contributions_and_completion_lock() {
    let mut d = District::open();
    let r = read_receipt(
        &d.cmd_as(exp::DEPOT_ID, 7, "offer", DEPOT_AT, "gear 3 1")
            .unwrap(),
    );
    assert_eq!(r.0, 3);
    d.cmd_as(exp::DEPOT_ID, 8, "offer", DEPOT_AT, "cable 4 2")
        .unwrap();
    d.cmd_as(exp::DEPOT_ID, 8, "offer", DEPOT_AT, "circuit 1 3")
        .unwrap();
    d.run(5);
    assert!(LAMPS.iter().all(|&l| d.name(l) == LAMP_ON));

    d.cmd_as(exp::PUMP_ID, 7, "offer", PUMP_AT, "iron_plate 4 10")
        .unwrap();
    d.cmd_as(exp::PUMP_ID, 8, "offer", PUMP_AT, "gear 2 11")
        .unwrap();
    d.cmd_as(exp::PUMP_ID, 8, "offer", PUMP_AT, "wire 4 12")
        .unwrap();
    d.run(30);

    let mid_depot = d.depot_view().unwrap();
    let mid_pump = d.pump_view().unwrap();
    assert!(mid_pump.water_l > DRY_ML / 1000 && mid_pump.water_l < FLOODED_ML / 1000);
    assert_eq!(mid_pump.state, exp::PumpState::Pumping);

    // 中途断线重连（存盘并重开宿主）。
    d.restart();
    let re_depot = d.depot_view().unwrap();
    let re_pump = d.pump_view().unwrap();
    assert_eq!(re_depot.lit, mid_depot.lit);
    assert_eq!(re_depot.completed_at_ms, mid_depot.completed_at_ms);
    assert_eq!(re_depot.contributions, mid_depot.contributions);
    assert_eq!(re_depot.revision, mid_depot.revision);
    assert_eq!(re_pump.water_l, mid_pump.water_l, "重连后水位不能回满");
    assert_eq!(
        re_pump.drainage_contributions,
        mid_pump.drainage_contributions
    );
    assert_eq!(re_pump.state, exp::PumpState::Pumping);

    // 继续抽水直到开闸竣工，再重连一次确认状态锁定。
    d.run(120);
    assert!(d.passage_open());
    let done_pump = d.pump_view().unwrap();
    assert_eq!(done_pump.state, exp::PumpState::Open);
    assert_eq!(done_pump.water_l, DRY_ML / 1000);
    d.restart();
    d.run(15);
    let final_pump = d.pump_view().unwrap();
    assert_eq!(final_pump.state, exp::PumpState::Open);
    assert_eq!(final_pump.water_l, DRY_ML / 1000);
    assert_eq!(
        final_pump.drainage_contributions,
        done_pump.drainage_contributions
    );
    assert!(map::passage()
        .into_iter()
        .all(|(p, _)| { d.snap.chunks[&at(p).chunk()].get(at(p).local()) == AIR }));
}
