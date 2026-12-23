//! S10 返工回归测试：双客户端并发不互吞、newcomer 全量不抢既有客户端更新、点焊效率覆写同步。
mod common;
use common::{Yard, CAR};
use mw_armor::{ArmorBudgetConfig, ArmorState, CellDamage, SeamId};
use mw_fleet::{apply_armor_delta, unpack_armor_delta, ArmorSyncTracker, Heading};
use std::collections::BTreeSet;

#[test]
fn two_clients_receive_identical_deltas_without_starving_each_other() {
    let budget = ArmorBudgetConfig::default();
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    let empty = BTreeSet::new();

    // 初始写入损伤，双客户端同波查询均拿到一致全量基线。
    y.fleet.armor_state_mut(key).unwrap().set_cell_damage(
        [1, 0, 0],
        CellDamage {
            dent_q: -80,
            strain_q: 20,
            normal_offset: [0.0; 3],
        },
    );
    let a0 = y.fleet.collect_armor_deltas_for_client(1, &[key], &empty);
    let b0 = y.fleet.collect_armor_deltas_for_client(2, &[key], &empty);
    assert_eq!(a0.len(), 1);
    assert_eq!(a0, b0);

    // 再次无变化查询，双客户端均无冗余包。
    assert!(y
        .fleet
        .collect_armor_deltas_for_client(1, &[key], &empty)
        .is_empty());
    assert!(y
        .fleet
        .collect_armor_deltas_for_client(2, &[key], &empty)
        .is_empty());

    // 继续加深同一格，客户端 A 先读不得吞掉客户端 B 的增量。
    let mut client_a = ArmorState::new();
    let mut client_b = ArmorState::new();
    assert!(apply_armor_delta(
        &mut client_a,
        &unpack_armor_delta(&a0[0], &budget).unwrap()
    ));
    assert!(apply_armor_delta(
        &mut client_b,
        &unpack_armor_delta(&b0[0], &budget).unwrap()
    ));

    y.fleet.armor_state_mut(key).unwrap().set_cell_damage(
        [1, 0, 0],
        CellDamage {
            dent_q: -210,
            strain_q: 95,
            normal_offset: [0.0, 0.96, 0.28],
        },
    );
    let a1 = y.fleet.collect_armor_deltas_for_client(1, &[key], &empty);
    let b1 = y.fleet.collect_armor_deltas_for_client(2, &[key], &empty);
    assert_eq!(a1.len(), 1);
    assert_eq!(a1, b1);
    assert!(!a1[0].is_full);
    assert!(apply_armor_delta(
        &mut client_a,
        &unpack_armor_delta(&a1[0], &budget).unwrap()
    ));
    assert!(apply_armor_delta(
        &mut client_b,
        &unpack_armor_delta(&b1[0], &budget).unwrap()
    ));
    assert_eq!(client_a.cells(), client_b.cells());
    assert_eq!(client_a.dent_q([1, 0, 0]), -210);
}

#[test]
fn newcomer_full_snapshot_does_not_drop_existing_client_update() {
    let mut server = ArmorState::new();
    let mut tracker = ArmorSyncTracker::new();
    let (mut client_existing, mut client_new) = (ArmorState::new(), ArmorState::new());

    server.set_cell_damage(
        [0, 0, 1],
        CellDamage {
            dent_q: -50,
            strain_q: 10,
            normal_offset: [0.0; 3],
        },
    );
    let d1 = tracker.drain_delta(&mut server).unwrap();
    assert!(apply_armor_delta(&mut client_existing, &d1));

    // 模拟拆分或状态变化后标记 force_full，且 newcomer 先拉取 full_snapshot。
    server.set_cell_damage(
        [0, 0, 2],
        CellDamage {
            dent_q: -140,
            strain_q: 45,
            normal_offset: [0.0; 3],
        },
    );
    tracker.mark_force_full();
    let full = tracker.full_snapshot(&server).expect("newcomer snapshot");
    assert!(full.rev > d1.rev);
    assert!(apply_armor_delta(&mut client_new, &full));

    // 既有客户端按旧游标 d1.rev 拉取时仍必须收到更新且与 newcomer 完全一致。
    let catchup = tracker
        .delta_for_client(&server, d1.rev)
        .expect("existing client must still receive update");
    assert!(catchup.rev > d1.rev);
    assert!(apply_armor_delta(&mut client_existing, &catchup));
    assert_eq!(client_existing.cells(), client_new.cells());
    assert_eq!(client_existing.dent_q([0, 0, 2]), -140);
}

#[test]
fn seam_efficiency_override_only_change_is_synced() {
    let mut server = ArmorState::new();
    let mut tracker = ArmorSyncTracker::new();
    let mut client = ArmorState::new();

    server.mark_seam_severed(SeamId(3));
    server.set_seam_damage_q(SeamId(3), 300);
    let d1 = tracker.drain_delta(&mut server).unwrap();
    assert!(apply_armor_delta(&mut client, &d1));

    // 模拟点焊维修：清零接缝损伤、解除断开并仅写入 seam_efficiency_override。
    server.set_seam_damage_q(SeamId(3), 0);
    server.clear_seam_severed(SeamId(3));
    server.set_seam_efficiency_override(SeamId(3), Some(0.8));
    let d2 = tracker.drain_delta(&mut server).unwrap();
    assert!(apply_armor_delta(&mut client, &d2));
    assert_eq!(client.seam_efficiency_override(SeamId(3)), Some(0.8));

    // 仅调整效率覆盖值（不改 damage_q/severed/patch_anchor）也必须触发增量同步。
    server.set_seam_efficiency_override(SeamId(3), Some(0.95));
    let d3 = tracker
        .drain_delta(&mut server)
        .expect("efficiency-only update must sync");
    assert!(d3.rev > d2.rev);
    assert!(apply_armor_delta(&mut client, &d3));
    assert_eq!(client.seam_efficiency_override(SeamId(3)), Some(0.95));
}
