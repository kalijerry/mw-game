//! 从 `port_replay` 拆出：`fluid_and_item_ports_replay_from_journal_exactly_once`、`mid_transfer_port_save_and_reopen_conserves_fluid_and_items`。

use super::*;

#[test]
fn fluid_and_item_ports_replay_from_journal_exactly_once() {
    let store_dir = tempfile::tempdir().unwrap();
    let logs = tempfile::tempdir().unwrap();
    let revs = [([0, 0, 0], 1)].into();
    let (mut before, snap, fluid) = build_port_server(store_dir.path(), true, 8, 2_000);
    before.storage.handoff = Some(HandoffLog::open(logs.path()).unwrap());
    let mut now = 0;
    run_beats(&mut before, &snap, &revs, &mut now, 4);
    assert_eq!(net_totals(&mut before), (2_000, 8));
    // 存档点在两条端口命令之前，rev = 0。
    save_checkpoint(store_dir.path(), &mut before);

    send_at(&mut before, 1, OUT, VaultOp::Gear(GearOp::PortFluid)).unwrap();
    let pick = VaultOp::Gear(GearOp::PortItem {
        item: "plank".into(),
    });
    send_at(&mut before, 2, OUT, pick).unwrap();
    let expected_port = port_state(&mut before);
    assert!(!expected_port.0.is_empty() && expected_port.1 == "plank");
    let log = before.storage.handoff.take();

    // 模拟崩溃后从旧存档点恢复：重放两条端口命令恰好一次。
    let (mut after, after_snap, _) = build_port_server(store_dir.path(), false, 0, 0);
    after.storage.handoff = log;
    recover(&mut after, 0).unwrap();
    assert_eq!(after.factory.as_ref().unwrap().vault_rev(), 2);
    assert_eq!(port_state(&mut after), expected_port);
    run_beats(&mut after, &after_snap, &revs, &mut now, 4);
    assert_eq!(target_contents(&mut after), Some((fluid, 2_000)));
    assert_eq!(chest_count(&after.chests.containers, INTO), 8);
    assert_eq!(net_totals(&mut after), (0, 0));

    // 二次重放：存档已到 rev=2，未截断的旧日志会被拒绝，导出口设置不会被再次翻转。
    save_checkpoint(store_dir.path(), &mut after);
    let log = after.storage.handoff.take();
    let (mut third, _, _) = build_port_server(store_dir.path(), false, 0, 0);
    third.storage.handoff = log;
    assert!(recover(&mut third, 0).is_err());
    assert_eq!(third.factory.as_ref().unwrap().vault_rev(), 2);
    assert_eq!(port_state(&mut third), expected_port);
}

#[test]
fn mid_transfer_port_save_and_reopen_conserves_fluid_and_items() {
    let store_dir = tempfile::tempdir().unwrap();
    let revs = [([0, 0, 0], 1)].into();
    let (mut first, snap, fluid) = build_port_server(store_dir.path(), true, 10, 3_000);
    let mut now = 0;
    run_beats(&mut first, &snap, &revs, &mut now, 6);
    assert_eq!(net_totals(&mut first), (3_000, 10));
    let host = first.factory.as_mut().unwrap();
    assert!(host.vault_apply(OUT, &VaultOp::Gear(GearOp::PortFluid)));
    let pick = VaultOp::Gear(GearOp::PortItem {
        item: "plank".into(),
    });
    assert!(host.vault_apply(OUT, &pick));
    // 只走一拍：搬出 1000 mL 液体和 4 块木板。
    run_beats(&mut first, &snap, &revs, &mut now, 1);
    let mid_net = net_totals(&mut first);
    let mid_tank = target_contents(&mut first).map_or(0, |(_, n)| n);
    let mid_box = chest_count(&first.chests.containers, INTO);
    assert_eq!(
        (
            mid_net.0 + u64::from(mid_tank),
            mid_net.1 + u64::from(mid_box)
        ),
        (3_000, 10)
    );
    assert!(mid_tank > 0 && mid_box > 0 && mid_net.0 > 0 && mid_net.1 > 0);
    save_checkpoint(store_dir.path(), &mut first);

    let (mut second, snap2, _) = build_port_server(store_dir.path(), false, 0, 0);
    // 储罐状态随 FactoryHost 存档保存，重开后应保留中途已搬运的液体量。
    assert_eq!(target_contents(&mut second), Some((fluid, mid_tank)));
    let plank = second.chests.items().id("plank").unwrap();
    let mut into = vec![None; 27];
    into[0] = Some(mw_items::ItemStack::new(plank, mid_box));
    second.chests.containers.set_slots(INTO, into);
    run_beats(&mut second, &snap2, &revs, &mut now, 6);
    assert_eq!(target_contents(&mut second), Some((fluid, 3_000)));
    assert_eq!(chest_count(&second.chests.containers, INTO), 10);
    assert_eq!(net_totals(&mut second), (0, 0));
}
