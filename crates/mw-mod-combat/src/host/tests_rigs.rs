//! 后期守卫塔（`rig`）、捕兽夹（`snare`/`rearm`）与玩家护盾宿主接口的单元测试。

use super::tests::open_empty;
use super::*;
use mw_combat::tools_base_turrets_later::SNARE_DAMAGE;

const MOB: &str = "base:mob_wanderer";

fn adopt(host: &mut CombatHost, id: u64, kind: &str, cell: [i64; 3], hp: u32) {
    let [x, y, z] = cell;
    host.send(0, &format!("adopt {id} {kind} {x} {y} {z} {hp} {hp} 0 -"));
}

#[test]
fn rig_syncs_charges_filters_fires_and_removes_cleanly() {
    let mut host = open_empty(1);
    let at = [0, 5, 0];
    host.sync_block(0, at, "base:guard_turret_t1");
    host.sync_block(0, at, "base:guard_turret_t1");
    assert_eq!(host.sites(), vec![(at, SiteKind::GuardTurretT1)]);
    assert_eq!(host.rig_at(at).unwrap().energy(), 0);

    // 玩家与中立类别始终不可勾选。
    assert!(!host.rig_set_target(0, at, CreatureKind::Player, true));
    assert!(!host.rig_set_target(0, at, CreatureKind::Neutral, true));
    // 取消地表目标后，地表敌怪不会被射击。
    assert!(host.rig_set_target(0, at, CreatureKind::Surface, false));
    assert_eq!(host.rig_charge(0, at, 200), 200);
    adopt(&mut host, 1, MOB, [4, 5, 0], 10);
    assert!(host.settle(1_000, &[]).hits.is_empty());
    assert_eq!(host.rig_at(at).unwrap().energy(), 200);

    // 重新允许地表目标：开火命中造成 6 点伤害并耗电 200。
    assert!(host.rig_set_target(1_000, at, CreatureKind::Surface, true));
    let out = host.settle(2_000, &[]);
    assert_eq!(out.hits.len(), 1);
    assert_eq!(out.hits[0].damage, 6);
    assert_eq!(host.view().enemies[&1].fighter.hp, 4);
    assert_eq!(host.rig_at(at).unwrap().energy(), 0);

    // 拆掉方块后不再残留幽灵炮塔。
    host.sync_block(2_000, at, "base:air");
    assert!(host.rig_at(at).is_none());
    assert!(host.sites().is_empty());
}

#[test]
fn rig_upgrades_and_expander_round_trip_through_save() {
    let mut host = open_empty(7);
    let at = [2, 5, 2];
    host.sync_block(0, at, "base:guard_turret_t2");
    host.rig_add_upgrade(0, at, Upgrade::Range).unwrap();
    host.rig_add_upgrade(0, at, Upgrade::Efficiency).unwrap();
    assert!(host.rig_add_upgrade(0, at, Upgrade::Rate).is_err());
    host.rig_attach_expander(0, at).unwrap();
    assert_eq!(host.rig_at(at).unwrap().range(), 32);
    assert_eq!(host.rig_at(at).unwrap().shot_energy(), 300);
    assert_eq!(host.rig_at(at).unwrap().reserve(), 20);
    // 节能改装后的 T2 依然能被准确识别为 GuardTurretT2。
    assert_eq!(host.sites(), vec![(at, SiteKind::GuardTurretT2)]);

    let bytes = host.save();
    let (back, note) = CombatHost::open(7, 0, Some(&bytes), &super::tests::NoBook).unwrap();
    assert!(note.is_none());
    assert_eq!(back.view(), host.view());
    assert_eq!(back.sites(), vec![(at, SiteKind::GuardTurretT2)]);
}

#[test]
fn snare_triggers_once_and_rearms_via_host_api() {
    let mut host = open_empty(3);
    let block = [3, 4, 3];
    host.sync_block(0, block, "base:snare_trap");
    assert_eq!(host.snare_armed(block), Some(true));
    adopt(&mut host, 1, MOB, [3, 5, 3], 10);

    let first = host.settle(1_000, &[]);
    assert_eq!(first.hits.len(), 1);
    assert_eq!(first.hits[0].damage, SNARE_DAMAGE);
    assert_eq!(host.snare_armed(block), Some(false));

    // 合拢期间不再触发。
    assert!(host.settle(2_000, &[]).hits.is_empty());
    // 重新张开后下一整秒再次触发。
    assert!(host.rearm_snare(2_000, block));
    assert_eq!(host.snare_armed(block), Some(true));
    let second = host.settle(3_000, &[]);
    assert_eq!(second.hits.len(), 1);
    assert_eq!(second.hits[0].damage, SNARE_DAMAGE);
    assert_eq!(host.view().enemies[&1].fighter.hp, 2);

    host.sync_block(3_000, block, "base:air");
    assert_eq!(host.snare_armed(block), None);
    assert!(!host.rearm_snare(3_000, block));
}

#[test]
fn shield_host_api_blocks_auto_lowers_regens_and_persists() {
    let mut host = open_empty(5);
    let p = 42u64;
    assert!(host.shield_set(0, p, 4).is_err());
    host.shield_set(0, p, 20).unwrap();
    assert_eq!(host.shield_raise(100, p).unwrap(), 20);
    assert_eq!(
        host.shield_status_line(p, 100).as_deref(),
        Some("shield 20 20 1 0")
    );

    // 背面来袭不挡。
    let back = host.shield_block(p, 3, (0, -1), (0, 1), 150).unwrap();
    assert_eq!(
        (back.blocked, back.passed, back.auto_lowered),
        (0, 3, false)
    );

    // 正面来袭 6 点伤害：20 点能量每 5 点挡 1 伤，挡 4 穿 2，自动收盾并需松开。
    let front = host.shield_block(p, 6, (0, -1), (0, -1), 200).unwrap();
    assert_eq!(
        (front.blocked, front.passed, front.auto_lowered),
        (4, 2, true)
    );
    assert_eq!(
        host.shield_status_line(p, 200).as_deref(),
        Some("shield 0 20 0 1")
    );

    // 存档往返后状态与延迟回复保持一致。
    let bytes = host.save();
    let (mut restored, note) =
        CombatHost::open(5, 200, Some(&bytes), &super::tests::NoBook).unwrap();
    assert!(note.is_none());
    assert_eq!(
        restored.shield_status_line(p, 1_199).as_deref(),
        Some("shield 0 20 0 1")
    );
    assert_eq!(
        restored.shield_status_line(p, 2_200).as_deref(),
        Some("shield 20 20 0 1")
    );
    assert!(restored.shield_raise(2_200, p).is_err());
    assert_eq!(restored.shield_lower(2_300, p), Some(20));
    assert_eq!(restored.shield_raise(2_400, p), Ok(20));
    assert!(restored.shield_drop(2_500, p));
    assert!(restored.shield_status_line(p, 2_500).is_none());
}

#[test]
fn assembled_tower_has_both_upgrades_and_reserve() {
    let mut host = open_empty(1);
    let at = [0, 5, 0];
    host.sync_block(0, at, "base:guard_turret_t3");
    let tower = host.rig_at(at).unwrap();
    assert_eq!(tower.range(), 40);
    assert_eq!(tower.shot_energy(), 600);
    assert_eq!(tower.reserve(), 20);
}
