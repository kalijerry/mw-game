//! 服务端后期守卫塔 `rig`、捕兽夹 `snare`/`rearm` 与玩家战斗护盾同步/存档的集成测试。

use super::ground::flag_table;
use super::*;
use crate::authority::terrain::TerrainSnapshot;
use crate::authority::wildlife::Wildlife;
use mw_mod_combat::host::{SiteKind, BASE_MOB_HP, MOB_KINDS, MOB_SPEC, MOB_WANDERER_KIND};
use mw_runtime::{MemoryStore, Residency, System};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos};
use std::collections::{BTreeMap, BTreeSet};

const SEED: i64 = 17;

fn site_names() -> Vec<String> {
    [
        "base:air",
        "base:dirt",
        "base:guard_turret_t1",
        "base:snare_trap",
        "base:alarm_siren",
    ]
    .map(String::from)
    .into()
}

fn server_with_sites() -> (CombatServer, Wildlife, TerrainSnapshot) {
    let names = site_names();
    let loaded = BTreeSet::from([ChunkPos::new(0, 0, 0)]);
    let wildlife = Wildlife::open_with(
        &mut MemoryStore::default(),
        SEED,
        0,
        &loaded,
        Default::default(),
        &MOB_KINDS.map(|k| (k, MOB_SPEC)),
    )
    .unwrap();
    let combat = CombatServer {
        host: CombatHost::new(SEED as u64),
        trail: Default::default(),
        last_ms: 0,
        hits: VecDeque::new(),
        flags: flag_table(&names).unwrap(),
        hulls: crate::authority::block_table::WalkDefs::hulls(&names)
            .unwrap()
            .into(),
        weather: WeatherRegistry::new(),
        passive: BTreeSet::new(),
        sites: super::sites::SiteScan::new(&names),
        owners: Default::default(),
        told: Vec::new(),
    };
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 4, z), BlockId(1));
        }
    }
    let mut snap = TerrainSnapshot::default();
    snap.chunks.insert(ChunkPos::new(0, 0, 0), chunk);
    (combat, wildlife, snap)
}

#[test]
fn rig_syncs_from_chunk_charges_by_signal_kills_and_clears_on_break() {
    let (mut combat, mut wildlife, mut snap) = server_with_sites();
    let turret = [2, 5, 2];
    snap.chunks
        .get_mut(&ChunkPos::new(0, 0, 0))
        .unwrap()
        .set(LocalPos::new(2, 5, 2), BlockId(2));
    let mut revs = BTreeMap::from([([0, 0, 0], 1u64)]);
    let mob = wildlife
        .spawn_with(
            MOB_WANDERER_KIND,
            [5_500, 5_000, 2_500],
            Residency::Persistent,
        )
        .unwrap();
    combat.host.adopt(
        0,
        mob,
        MOB_WANDERER_KIND,
        &wildlife.actor_record(mob).unwrap().pose,
    );

    // 未通电时不会开火。
    assert!(combat
        .sync_and_settle(&snap, &revs, &[], &|_| false, 1_000)
        .is_empty());
    assert_eq!(combat.host.sites(), vec![(turret, SiteKind::GuardTurretT1)]);
    assert_eq!(combat.host.rig_at(turret).unwrap().energy(), 0);

    // 通电按整秒补能（分小步推进与单步结果一致）：T1 每发 6 伤，10 血第 2 秒击倒。
    for now in [1_250, 1_500, 1_750, 2_000] {
        let out = combat.sync_and_settle(&snap, &revs, &[], &|c| c == turret, now);
        assert!(out.is_empty());
    }
    assert_eq!(combat.host.view().enemies[&mob].fighter.hp, BASE_MOB_HP - 6);
    let killed = combat.sync_and_settle(&snap, &revs, &[], &|c| c == turret, 3_000);
    assert_eq!(killed, vec![(mob, 1)]);

    // 拆除炮塔方块后撤销登记，不留幽灵炮塔。
    snap.chunks
        .get_mut(&ChunkPos::new(0, 0, 0))
        .unwrap()
        .set(LocalPos::new(2, 5, 2), BlockId(0));
    revs.insert([0, 0, 0], 2);
    combat.sync_and_settle(&snap, &revs, &[], &|_| true, 4_000);
    assert!(combat.host.sites().is_empty());
    assert!(combat.host.rig_at(turret).is_none());
}

#[test]
fn snare_triggers_roots_and_rearms_through_authority_site_scan() {
    let (mut combat, mut wildlife, mut snap) = server_with_sites();
    let trap_block = [4, 4, 4];
    snap.chunks
        .get_mut(&ChunkPos::new(0, 0, 0))
        .unwrap()
        .set(LocalPos::new(4, 4, 4), BlockId(3));
    let revs = BTreeMap::from([([0, 0, 0], 1u64)]);
    let mob = wildlife
        .spawn_with(
            MOB_WANDERER_KIND,
            [4_500, 5_000, 4_500],
            Residency::Persistent,
        )
        .unwrap();
    combat.host.adopt(
        0,
        mob,
        MOB_WANDERER_KIND,
        &wildlife.actor_record(mob).unwrap().pose,
    );

    assert!(combat
        .sync_and_settle(&snap, &revs, &[], &|_| false, 1_000)
        .is_empty());
    assert_eq!(combat.host.snare_armed(trap_block), Some(false));
    assert!(combat.host.view().later.sites.rooted(mob, 3_999));
    assert_eq!(combat.host.view().enemies[&mob].fighter.hp, BASE_MOB_HP - 4);

    // 重新张开后再踩触发，下一次再踩即可击倒。
    assert!(combat.rearm_snare(1_500, trap_block));
    combat.sync_and_settle(&snap, &revs, &[], &|_| false, 2_000);
    assert_eq!(combat.host.view().enemies[&mob].fighter.hp, BASE_MOB_HP - 8);
    assert!(combat.rearm_snare(2_500, trap_block));
    let killed = combat.sync_and_settle(&snap, &revs, &[], &|_| false, 3_000);
    assert_eq!(killed, vec![(mob, 1)]);
}

#[test]
fn turret_killing_active_trial_boss_does_not_drop_duplicate_bone_loot() {
    let (mut combat, _, mut snap) = server_with_sites();
    let turret = [2, 5, 2];
    snap.chunks
        .get_mut(&ChunkPos::new(0, 0, 0))
        .unwrap()
        .set(LocalPos::new(2, 5, 2), BlockId(2));
    let revs = BTreeMap::from([([0, 0, 0], 1u64)]);
    // 借用试炼系统：强制把首领置于炮塔射程内并确认击倒后战利品归零（只走试炼账本）。
    let mut sys = mw_mod_combat::CombatSystem::new(SEED as u64).unwrap();
    sys.command(0, b"trial_start 3 5 2 0").unwrap();
    let boss_at = mw_mod_combat::trial::TRIAL_PREP_MS + mw_mod_combat::trial::TRIAL_WAVE_MS * 3;
    sys.advance_trial(boss_at);
    let boss_id = sys.view().trial.boss_id().expect("boss should be active");
    // 清掉其他波次怪并把首领移至守卫塔射程内，确保守卫塔唯一且明确地命中首领。
    let others: Vec<u64> = sys
        .view()
        .enemies
        .keys()
        .copied()
        .filter(|&id| id != boss_id)
        .collect();
    for id in others {
        sys.command(boss_at, format!("despawn {id}").as_bytes())
            .unwrap();
    }
    sys.command(boss_at, format!("move {boss_id} 3 5 2").as_bytes())
        .unwrap();
    let boss_hp = sys.view().enemies[&boss_id].fighter.hp;
    if boss_hp > 6 {
        sys.command(boss_at, format!("hit {boss_id} {}", boss_hp - 6).as_bytes())
            .unwrap();
    }
    let mut store = MemoryStore::default();
    store
        .write_state(mw_mod_combat::host::COMBAT_STATE_DOMAIN, &{
            let mut w = mw_runtime::Writer::new();
            w.u32(4).bytes(&sys.save());
            w.finish()
        })
        .unwrap();
    let (mut host, _) = CombatHost::open(
        SEED as u64,
        boss_at,
        store
            .read_state(mw_mod_combat::host::COMBAT_STATE_DOMAIN)
            .unwrap()
            .as_deref(),
        &NoActors,
    )
    .unwrap();
    host.sync_block(boss_at, turret, "base:guard_turret_t1");
    host.rig_charge(boss_at, turret, 200);
    combat.host = host;
    let killed = combat.sync_and_settle(&snap, &revs, &[], &|_| false, boss_at + 1_000);
    assert_eq!(killed, vec![(boss_id, 0)]);
}

struct NoActors;
impl mw_mod_combat::host::ActorLookup for NoActors {
    fn actor(&self, _: u64) -> Option<mw_mod_combat::host::ActorInfo> {
        None
    }
}
