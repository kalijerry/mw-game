//! `mw-mod-combat` 护盾、试炼波次/首领/通关与存档往返集成测试。

use mw_combat::trial::{
    FailReason, TrialPhase, DEFAULT_WAVES, TRIAL_LEAVE_GRACE_MS, TRIAL_PREP_MS, TRIAL_WAVE_MS,
};
use mw_mod_combat::{CombatModule, CombatSnapshot, CombatSystem, COMBAT_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, System, World, WorldConfig};

fn build(threads: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(CombatModule);
    set.build(WorldConfig {
        threads,
        seed: 29,
        ..Default::default()
    })
    .unwrap()
}

fn run(w: &mut World, text: &str) -> Result<u32, String> {
    let rev = w.revision(COMBAT_ID).unwrap();
    let receipt = w
        .submit(RawCmd {
            target: COMBAT_ID.into(),
            player: 1,
            op: rev + 1,
            expected_revision: rev,
            payload: text.as_bytes().to_vec(),
        })
        .map_err(|_| text.to_string())?;
    Ok(u32::from_le_bytes(receipt.output[..4].try_into().unwrap()))
}

fn snap(w: &World) -> &CombatSnapshot {
    w.snapshot::<CombatSnapshot>().unwrap().1
}

fn reload(w: &World, threads: usize) -> World {
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut next = build(threads);
    next.load(&mut store).unwrap();
    assert_eq!(w.digest(), next.digest());
    next
}

#[test]
fn shield_commands_persist_and_regen_deterministically() {
    let mut w = build(1);
    assert_eq!(run(&mut w, "shield_set 7 20"), Ok(20));
    assert!(run(&mut w, "shield_set 8 4").is_err());
    assert_eq!(run(&mut w, "shield_raise 7 100"), Ok(20));
    // 正面挡 4 点耗 20 能量并自动收盾，剩余伤害 2 点透传。
    assert_eq!(run(&mut w, "shield_block 7 6 0 1 0 1 200"), Ok(2));
    assert!(snap(&w).shields[&7].needs_release());
    assert_eq!(run(&mut w, "shield_value 7 1199"), Ok(0));
    assert_eq!(run(&mut w, "shield_value 7 2200"), Ok(20));
    assert!(run(&mut w, "shield_raise 7 2200").is_err());

    let mut w = reload(&w, 4);
    assert_eq!(run(&mut w, "shield_lower 7 2300"), Ok(20));
    assert_eq!(run(&mut w, "shield_raise 7 2400"), Ok(20));
    // 背后攻击不格挡。
    assert_eq!(run(&mut w, "shield_block 7 5 0 1 0 -1 2500"), Ok(5));
    assert_eq!(run(&mut w, "shield_value 7 2500"), Ok(20));
}

#[test]
fn trial_world_advance_step_splitting_is_identical() {
    let play = |threads, steps: &[u64]| {
        let mut w = build(threads);
        assert_eq!(run(&mut w, "trial_start 0 64 0 0"), Ok(1));
        for &dt in steps {
            w.advance(dt).unwrap();
        }
        assert!(matches!(
            snap(&w).trial.phase(),
            TrialPhase::Boss { phase: 1, .. }
        ));
        w.digest()
    };
    let total = TRIAL_PREP_MS + TRIAL_WAVE_MS * 3;
    let one = play(1, &[total]);
    assert_eq!(play(4, &[1, 2_999, 10_000, 10_000, 20_000, 20_000]), one);
}

#[test]
fn boss_victory_awards_once_and_reload_never_duplicates() {
    let mut w = build(1);
    run(&mut w, "trial_start 0 0 0 0").unwrap();
    w.advance(TRIAL_PREP_MS + TRIAL_WAVE_MS * 3).unwrap();
    let boss_id = snap(&w).trial.boss_id().expect("boss should be active");
    let boss_hp = snap(&w).enemies[&boss_id].fighter.hp;
    // 打进阶段 3。
    run(&mut w, &format!("hit {boss_id} {}", boss_hp - 1)).unwrap();
    let w = reload(&w, 2);
    assert!(matches!(
        snap(&w).trial.phase(),
        TrialPhase::Boss { phase: 3, .. }
    ));
    let mut w = w;
    run(&mut w, &format!("hit {boss_id} 1")).unwrap();
    assert!(matches!(
        snap(&w).trial.phase(),
        TrialPhase::Victory {
            run_id: 1,
            first_clear: true,
            ..
        }
    ));
    // 首领不混入普通 mobs loot，避免双发奖。
    assert!(snap(&w).later.loot.is_empty());
    let claimed = run(&mut w, "trial_claim 1").unwrap();
    assert!(claimed >= 3);
    assert_eq!(run(&mut w, "trial_claim 1"), Ok(0));
    let mut w = reload(&w, 4);
    assert_eq!(run(&mut w, "trial_claim 1"), Ok(0));
}

#[test]
fn retreat_and_absence_restore_arena_without_touching_existing_items() {
    let mut w = build(1);
    // 预置一只野外敌怪与待领战利品。
    run(&mut w, "adopt 50 base:mob_wanderer 2 0 2 10 10 0 -").unwrap();
    run(&mut w, "spawn_at 51 base:mob_wanderer 3 0 3 0 0 0").unwrap();
    run(&mut w, "hit 51 10").unwrap();
    let loot_before = snap(&w).later.loot.clone();
    let kills_before = snap(&w).kills;

    run(&mut w, "trial_start 0 0 0 0").unwrap();
    w.advance(TRIAL_PREP_MS).unwrap();
    assert_eq!(
        snap(&w).trial.entities().len(),
        DEFAULT_WAVES[0].budget as usize
    );
    run(&mut w, &format!("trial_retreat {}", TRIAL_PREP_MS + 100)).unwrap();
    assert!(matches!(
        snap(&w).trial.phase(),
        TrialPhase::Failed {
            reason: FailReason::Retreated,
            ..
        }
    ));
    assert_eq!(snap(&w).kills, kills_before, "撤退不计击倒");
    assert_eq!(snap(&w).later.loot, loot_before, "不吞也不多发已有掉落");
    assert!(snap(&w).enemies.contains_key(&50), "保留非试炼敌怪");
    assert_eq!(snap(&w).enemies.len(), 1);

    // 再次开场（沿用当前世界时钟 3000）并测试全员离场自动撤退。
    run(&mut w, "trial_start 0 0 0 3000").unwrap();
    w.advance(TRIAL_PREP_MS).unwrap();
    run(
        &mut w,
        &format!("trial_presence 0 {}", 3_000 + TRIAL_PREP_MS),
    )
    .unwrap();
    w.advance(TRIAL_LEAVE_GRACE_MS - 1).unwrap();
    assert!(snap(&w).trial.is_active());
    w.advance(1).unwrap();
    assert!(matches!(
        snap(&w).trial.phase(),
        TrialPhase::Failed {
            reason: FailReason::Retreated,
            ..
        }
    ));
    assert_eq!(snap(&w).enemies.len(), 1);
    assert_eq!(snap(&w).later.loot, loot_before);
}

#[test]
fn v3_save_without_shield_or_trial_decodes_cleanly() {
    // 独立手工构造最小合法 v3 域字节（无敌人、无炮塔、空 Later）。
    let mut w = mw_runtime::Writer::new();
    w.u64(0).u64(0).u64(0).u64(0).u8(0); // due, kills, spawn_counter, last_spawn_ms, regen
    w.u32(0).u32(0); // enemies, towers
    w.u32(0).bytes(&[1, 0, 0, 0, 0]); // traits, empty AngerBoard v1
    w.u32(0).u32(0).u32(0).u32(0).u32(0); // guards, protection, rigs, snares, loot
    w.u32(0).u32(0).u32(0).u32(0).u32(0); // sites: spikes, barricades, walls, sirens, status
    w.u32(0); // hounds
    let v3_bytes = w.finish();
    let sys = CombatSystem::new(29).unwrap();
    let restored = sys.restore(3, &v3_bytes).unwrap();
    assert!(restored.view().shields.is_empty());
    assert!(matches!(restored.view().trial.phase(), TrialPhase::Idle));
    // 也经 CombatHost::open 的 v3 旧壳读入验证兼容。
    let mut shell = mw_runtime::Writer::new();
    shell.u32(3).bytes(&v3_bytes);
    struct NoActors;
    impl mw_mod_combat::host::ActorLookup for NoActors {
        fn actor(&self, _: u64) -> Option<mw_mod_combat::host::ActorInfo> {
            None
        }
    }
    let (host, note) =
        mw_mod_combat::host::CombatHost::open(29, 0, Some(&shell.finish()), &NoActors).unwrap();
    assert!(note.is_none());
    assert!(host.view().shields.is_empty());
}
