//! `mw-mod-combat` 模组层首领事件与防线试炼接线集成测试。
//! 聚焦提前清波、首领阶段护卫、狂暴超时、二通奖励账本、异常指令隔离、v4 编解码与远坐标确定性。

use mw_combat::trial::{
    FailReason, TrialPhase, CLEAR_REWARD, DEFAULT_WAVES, FIRST_CLEAR_BONUS, TRIAL_BOSS_ENRAGE_MS,
    TRIAL_BOSS_KIND, TRIAL_PREP_MS, TRIAL_WAVE_MS,
};
use mw_mod_combat::{CombatModule, CombatSnapshot, CombatSystem, COMBAT_ID};
use mw_runtime::{Coord, MemoryStore, ModuleSet, RawCmd, System, World, WorldConfig};

const SEED: u64 = 43;
const BOSS_AT: u64 = TRIAL_PREP_MS + TRIAL_WAVE_MS * 3;

fn build(threads: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(CombatModule);
    set.build(WorldConfig {
        threads,
        seed: SEED,
        ..Default::default()
    })
    .unwrap()
}

fn submit(w: &mut World, text: &str) -> Result<u32, String> {
    let rev = w.revision(COMBAT_ID).unwrap();
    let before = w.digest();
    let payload = text.as_bytes().to_vec();
    let cmd = RawCmd {
        target: COMBAT_ID.into(),
        player: 1,
        op: rev + 1,
        expected_revision: rev,
        payload,
    };
    let receipt = w.submit(cmd).map_err(|_| {
        assert_eq!(w.digest(), before, "失败命令不得改动状态：{text}");
        text.to_string()
    })?;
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

fn sys_cmd(sys: &mut CombatSystem, now: u64, text: &str) -> u32 {
    let out = sys.command(now, text.as_bytes()).unwrap();
    u32::from_le_bytes(out[..4].try_into().unwrap())
}

fn escorts(s: &CombatSnapshot, boss_id: u64) -> Vec<u64> {
    s.trial
        .entities()
        .iter()
        .copied()
        .filter(|&id| id != boss_id)
        .collect()
}

#[test]
fn early_wave_clear_advances_to_boss_and_phase_escorts_spawn_in_arena() {
    let mut w = build(2);
    assert_eq!(submit(&mut w, "trial_start 12 64 -8 0"), Ok(1));
    w.advance(TRIAL_PREP_MS).unwrap();

    for (wave_idx, spec) in DEFAULT_WAVES.iter().enumerate() {
        let want = (wave_idx + 1) as u32;
        assert!(matches!(snap(&w).trial.phase(), TrialPhase::Wave { index, .. } if *index == want));
        let ids: Vec<u64> = snap(&w).trial.entities().iter().copied().collect();
        assert_eq!(ids.len(), spec.budget as usize);
        for id in ids {
            assert!(snap(&w).trial.in_arena(snap(&w).enemies[&id].pos));
            let hp = snap(&w).enemies[&id].fighter.hp;
            submit(&mut w, &format!("hit {id} {hp}")).unwrap();
        }
    }

    let boss_id = snap(&w).trial.boss_id().expect("三波清空应立即召出首领");
    assert_eq!(snap(&w).enemies[&boss_id].kind, TRIAL_BOSS_KIND);
    assert!(snap(&w).trial.in_arena(snap(&w).enemies[&boss_id].pos));

    let max_hp = snap(&w).enemies[&boss_id].fighter.max_hp;
    let dmg_p2 = max_hp - (max_hp * 2) / 3;
    submit(&mut w, &format!("hit {boss_id} {dmg_p2}")).unwrap();
    assert!(matches!(
        snap(&w).trial.phase(),
        TrialPhase::Boss { phase: 2, .. }
    ));
    let p2 = escorts(snap(&w), boss_id);
    assert_eq!(p2.len(), 1);
    assert!(snap(&w).trial.in_arena(snap(&w).enemies[&p2[0]].pos));

    // 跨存读档后进入阶段 3，应再刷 2 名护卫（共 3 名）。
    let mut w = reload(&w, 4);
    let dmg_p3 = snap(&w).enemies[&boss_id].fighter.hp - (max_hp / 3);
    submit(&mut w, &format!("hit {boss_id} {dmg_p3}")).unwrap();
    assert!(matches!(
        snap(&w).trial.phase(),
        TrialPhase::Boss { phase: 3, .. }
    ));
    let p3 = escorts(snap(&w), boss_id);
    assert_eq!(p3.len(), 3);
    for id in p3 {
        assert_eq!(snap(&w).enemies[&id].kind, "base:mob_slinger");
        assert!(snap(&w).trial.in_arena(snap(&w).enemies[&id].pos));
    }
}

#[test]
fn boss_enrage_timeout_cleans_boss_and_escorts_without_kills_or_loot() {
    let mut w = build(1);
    submit(&mut w, "trial_start 0 64 0 0").unwrap();
    let report = w.advance(BOSS_AT).unwrap();
    assert!(report.systems_run > 0);

    let boss_id = snap(&w).trial.boss_id().expect("应进入首领阶段");
    let max_hp = snap(&w).enemies[&boss_id].fighter.max_hp;
    let dmg = max_hp - (max_hp * 2) / 3;
    submit(&mut w, &format!("hit {boss_id} {dmg}")).unwrap();
    let wave_sum: usize = DEFAULT_WAVES.iter().map(|w| w.budget as usize).sum();
    assert_eq!(snap(&w).trial.entities().len(), wave_sum + 2);
    let (kills_before, loot_before) = (snap(&w).kills, snap(&w).later.loot.clone());

    w.advance(TRIAL_BOSS_ENRAGE_MS - 1).unwrap();
    assert!(snap(&w).trial.is_active());
    w.advance(1).unwrap();

    assert!(matches!(
        snap(&w).trial.phase(),
        TrialPhase::Failed {
            reason: FailReason::TimedOut,
            ..
        }
    ));
    assert!(snap(&w).trial.entities().is_empty());
    assert!(snap(&w).enemies.is_empty());
    assert_eq!(snap(&w).kills, kills_before, "狂暴超时清理不计击倒");
    assert_eq!(snap(&w).later.loot, loot_before, "狂暴超时清理不产生掉落");
    assert!(!snap(&w).trial.first_clear_done());
    assert!(snap(&w).trial.rewards().is_empty());
}

#[test]
fn second_clear_excludes_first_clear_bonus_and_defeat_command_cleans_up() {
    let mut sys = CombatSystem::new(SEED).unwrap();
    sys_cmd(&mut sys, 0, "trial_start 0 64 0 0");
    sys.advance_trial(BOSS_AT);
    let boss1 = sys.view().trial.boss_id().unwrap();
    let hp1 = sys.view().enemies[&boss1].fighter.hp;
    sys_cmd(&mut sys, BOSS_AT, &format!("hit {boss1} {hp1}"));

    assert!(sys.view().trial.first_clear_done());
    assert_eq!(sys.view().trial.first_clear_run_id(), Some(1));
    let r1 = sys.claim_trial_reward(1).expect("首通应有可领奖励");
    assert!(r1.first_clear);
    assert_eq!(r1.items.len(), CLEAR_REWARD.len() + FIRST_CLEAR_BONUS.len());
    assert!(sys.claim_trial_reward(1).is_none(), "重复领取应返回 None");

    // 第 2 场通过 trial_defeat 战败中止，清理残留敌人且不发奖。
    let t2 = BOSS_AT + 1_000;
    sys_cmd(&mut sys, t2, &format!("trial_start 0 64 0 {t2}"));
    let wave_at = t2 + TRIAL_PREP_MS;
    sys_cmd(&mut sys, wave_at, &format!("trial_advance {wave_at}"));
    assert!(!sys.view().enemies.is_empty());
    let def_cmd = format!("trial_defeat {}", wave_at + 500);
    assert_eq!(
        sys_cmd(&mut sys, wave_at + 500, &def_cmd),
        DEFAULT_WAVES[0].budget
    );
    assert!(matches!(
        sys.view().trial.phase(),
        TrialPhase::Failed {
            run_id: 2,
            reason: FailReason::Defeated,
            ..
        }
    ));
    assert!(sys.view().enemies.is_empty() && sys.claim_trial_reward(2).is_none());

    // 第 3 场二次通关只发放基础奖励，不含首通加成。
    let t3 = wave_at + 1_000;
    sys_cmd(&mut sys, t3, &format!("trial_start 0 64 0 {t3}"));
    sys.advance_trial(t3 + BOSS_AT);
    let boss3 = sys.view().trial.boss_id().unwrap();
    let hp3 = sys.view().enemies[&boss3].fighter.hp;
    sys_cmd(&mut sys, t3 + BOSS_AT, &format!("hit {boss3} {hp3}"));
    assert!(matches!(
        sys.view().trial.phase(),
        TrialPhase::Victory {
            run_id: 3,
            first_clear: false,
            ..
        }
    ));
    let r3 = sys.claim_trial_reward(3).expect("二通应发放基础奖励");
    assert!(!r3.first_clear);
    let want: Vec<_> = CLEAR_REWARD
        .iter()
        .map(|&(k, q)| (k.to_owned(), q))
        .collect();
    assert_eq!(r3.items, want);
}

#[test]
fn duplicate_start_and_invalid_trial_commands_leave_digest_unchanged() {
    let mut w = build(1);
    let bad = [
        "trial_retreat 0",
        "trial_defeat 0",
        "trial_start 1 2",
        "trial_start x 0 0 0",
        "trial_start 0 0 0 -1",
        "trial_presence bad 0",
        "trial_advance nope",
        "trial_claim nope",
    ];
    for cmd in bad {
        assert!(submit(&mut w, cmd).is_err(), "应拒收异常命令：{cmd}");
    }
    assert_eq!(submit(&mut w, "trial_claim 99"), Ok(0));
    assert_eq!(submit(&mut w, "trial_start 0 64 0 0"), Ok(1));
    assert!(submit(&mut w, "trial_start 10 64 10 0").is_err());
    assert!(matches!(
        snap(&w).trial.phase(),
        TrialPhase::Prep { run_id: 1, .. }
    ));
    assert_eq!(snap(&w).trial.anchor(), [0, 64, 0]);
}

type RelActor = ([Coord; 3], String, u32, u32, bool);

fn far_probe(anchor: [Coord; 3]) -> Vec<RelActor> {
    let mut sys = CombatSystem::new(SEED).unwrap();
    sys_cmd(
        &mut sys,
        0,
        &format!("trial_start {} {} {} 0", anchor[0], anchor[1], anchor[2]),
    );
    sys.advance_trial(BOSS_AT);
    let boss_id = sys.view().trial.boss_id().unwrap();
    let max_hp = sys.view().enemies[&boss_id].fighter.max_hp;
    let dmg = max_hp - (max_hp * 2) / 3;
    sys_cmd(&mut sys, BOSS_AT, &format!("hit {boss_id} {dmg}"));

    // v4 编解码往返校验与坏包拒收。
    let encoded = sys.save();
    let ver = sys.version();
    let back = sys.restore(ver, &encoded).unwrap();
    assert_eq!(back.view(), sys.view());
    let mut trailing = encoded.clone();
    trailing.push(0);
    assert!(back.restore(ver, &trailing).is_err());
    assert!(back.restore(99, &encoded).is_err());

    let mut out = Vec::new();
    for id in back.view().trial.entities() {
        let e = &back.view().enemies[id];
        let rel = [
            e.pos[0] - anchor[0],
            e.pos[1] - anchor[1],
            e.pos[2] - anchor[2],
        ];
        out.push((
            rel,
            e.kind.clone(),
            e.fighter.hp,
            e.fighter.max_hp,
            *id == boss_id,
        ));
    }
    out
}

#[test]
fn far_coord_boss_wiring_and_v4_codec_round_trip() {
    let origin = far_probe([0, 64, 0]);
    let wave_sum: usize = DEFAULT_WAVES.iter().map(|w| w.budget as usize).sum();
    assert_eq!(origin.len(), wave_sum + 2);
    for anchor in [
        [1_000_000, 64, -1_000_000],
        [-2_000_000_000, 64, 2_000_000_000],
        [99_900_000_000, 64, -99_900_000_000],
    ] {
        assert_eq!(far_probe(anchor), origin, "远坐标锚点 {anchor:?}");
    }
}
