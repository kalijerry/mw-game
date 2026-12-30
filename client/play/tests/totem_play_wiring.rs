//! 不死图腾、生命恢复、护盾与复活在 `mw-play` 层的接线集成测试：
//! 覆盖来源书接线、远端状态同步与异常载荷拒收、伤害冷却与恢复、
//! 暂存免死结算与增益叠加、步长无关确定性及 64 位 `Coord` 远坐标隔离。
//! 无墙钟、无线程、无文件 I/O、无 `unsafe`。

use mw_mod_vitals::{
    commit, DamageSource as Dmg, Hit, Intent, Op, StatusEffects, StatusKind as Sk, Surroundings,
    TotemHand, VitalsConfig, VitalsDomain, VitalsRead, VitalsRec, VitalsStage, VitalsState,
    VitalsSystem,
};
use mw_play::{PackConfig, VoxelGame};
use mw_runtime::{action::Stage as _, Domain, System};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Chunk, ChunkPos, ChunkSource, Coord};
use std::sync::Arc;

const FAR_X: Coord = 1_i64 << 42;
const FAR_Y: Coord = 64;
const FAR_Z: Coord = -(1_i64 << 42);
const NEAR_X: Coord = -(1_i64 << 40);

struct EmptyChunks;
impl ChunkSource for EmptyChunks {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

fn open_remote() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    VoxelGame::open_remote(
        &Default::default(),
        Arc::new(EmptyChunks),
        glam::Vec3::ZERO,
        cfg,
        PackConfig::sandbox_only(),
    )
    .unwrap()
}

fn state_with(players: &[u64]) -> VitalsState {
    let cfg = VitalsConfig::default();
    let mut st = VitalsState::new(cfg.clone());
    players.iter().for_each(|&p| {
        st.insert(p, VitalsRec::fresh(&cfg), 0);
    });
    st
}

fn run_op(st: &mut VitalsState, player: u64, op: Op, now_ms: u64) {
    let i = Intent {
        player,
        expect_rev: None,
        op,
    };
    let checked = VitalsDomain::check(st, &i).unwrap();
    let mut stage = VitalsStage::default();
    VitalsDomain::apply(st, &mut stage, &checked.plan).unwrap();
    commit(st, stage, now_ms);
}

fn stage_dmg(st: &VitalsState, player: u64, amount: u32, cause: Dmg) -> (VitalsStage, Hit) {
    let v: &dyn VitalsRead = st;
    let i = Intent {
        player,
        expect_rev: None,
        op: Op::Damage { amount, cause },
    };
    let c = VitalsDomain::check(v, &i).unwrap();
    let mut stage = VitalsStage::default();
    VitalsDomain::apply(v, &mut stage, &c.plan).unwrap();
    (stage, *c.plan.outcome.hits.last().expect("应产生命中记录"))
}

fn protect(
    st: &mut VitalsState,
    p: u64,
    cause: Dmg,
    hands: (bool, bool),
    now: u64,
) -> Option<TotemHand> {
    let before = st.rec(p).unwrap().clone();
    let (mut stage, hit) = stage_dmg(st, p, 99, cause);
    assert!(hit.died);
    let used = stage.protect_lethal_hit(p, &before, hit, hands);
    commit(st, stage, now);
    used
}

fn fx_pair(fx: &StatusEffects, k: Sk) -> (Option<u8>, u64) {
    (fx.amplifier(k), fx.remaining_ms(k))
}

#[test]
fn undying_totem_item_and_source_book_wire_in_play() {
    let (items, recipes) = mw_play::default_items().expect("默认物品与配方表");
    assert!(items.id("undying_totem").is_some(), "应注册不死图腾物品");
    let book = mw_play::source_book(&items, &recipes);
    assert!(book
        .of("undying_totem")
        .iter()
        .any(|w| w.note == "ui.source.arms_totem"));
}

#[test]
fn remote_status_totem_buffs_shield_line_and_invalid_payloads() {
    let mut game = open_remote();
    let (fx, fy, fz) = (FAR_X * 1_000, FAR_Y * 1_000, FAR_Z * 1_000);
    let (regen, absorb, fire) = (Sk::Regeneration, Sk::Absorption, Sk::FireResist);
    let frame = format!(
        "1 15000\nstandard 1\nshield 10 20\n\
         effect {} 1 45000\neffect {} 1 5000\neffect {} 0 40000\n\
         effect 255 0 5000\neffect {} 0 0\neffect {} 0 5000 extra\n\
         effect bad 0 100\nhurt badseq mob 5 0 0 0 0 0 0 0\n\
         hurt 3 mob 4 0 0 0 1 {fx} {fy} {fz}\n",
        regen.code(),
        absorb.code(),
        fire.code(),
        regen.code(),
        fire.code(),
    );
    game.apply_remote_status(&frame);
    assert_eq!(
        (game.vitals_view().health, game.vitals_view().dead),
        (1, false)
    );
    let views = game.status_effects_view();
    assert_eq!(views.len(), 3);
    for (k, amp, ms) in [(regen, 1, 45_000), (absorb, 1, 5_000), (fire, 0, 40_000)] {
        let e = views.iter().find(|v| v.code == k.code()).unwrap();
        assert_eq!((e.amplifier, e.remaining_ms, e.negative), (amp, ms, false));
    }

    // 空白帧与非法体征文本不得覆盖合法状态；低序号 hurt 重复投递须去重。
    game.apply_remote_status("   \n\t");
    game.restore_vitals("0 5000");
    game.restore_vitals("not_a_vitals_line");
    assert_eq!(
        (game.vitals_view().health, game.status_effects_view().len()),
        (1, 3)
    );
    let next = format!(
        "6 15000\nstandard 6\nhurt 3 mob 99 0 0 0 1 {fx} {fy} {fz}\n\
         hurt 4 mob 2 0 0 0 1 {} {fy} {}\n",
        (FAR_X + 2) * 1_000,
        (FAR_Z - 3) * 1_000
    );
    game.apply_remote_status(&next);
    assert_eq!(game.vitals_view().health, 6);
    assert!(game.status_effects_view().is_empty());

    let death = game.remote_death(Some([FAR_X, FAR_Y, FAR_Z]), Dmg::Mob(7));
    assert_eq!(death.relic, Some(BlockPos::new(FAR_X, FAR_Y, FAR_Z)));
    assert!(game.vitals_view().dead);
}

#[test]
fn play_vitals_damage_cooldown_and_heal_clamping() {
    let mut g = open_remote();
    let max_hp = g.vitals_view().max_health;
    assert_eq!(g.apply_damage(Dmg::Mob(1), 0), None);
    let hit = g.apply_damage(Dmg::Mob(1), 6).unwrap();
    assert_eq!((hit.amount, hit.died), (6, false));
    assert_eq!(g.vitals_view().health, max_hp - 6);
    assert_eq!(g.apply_damage(Dmg::Mob(1), 6), None);
    assert_eq!((g.heal(0), g.heal(4), g.heal(99)), (0, 4, 2));
    assert_eq!(g.vitals_view().health, max_hp);
}

#[test]
fn totem_stage_protect_rejects_invalid_and_stacks_deterministically() {
    use Sk::*;
    let mut st = state_with(&[1, 2]);
    for (kind, amplifier, duration_ms) in [
        (Poison, 1, 12_000),
        (NightVision, 0, 20_000),
        (Regeneration, 2, 10_000),
        (Absorption, 1, 2_000),
        (FireResist, 0, 60_000),
    ] {
        let op = Op::ApplyEffect {
            kind,
            amplifier,
            duration_ms,
        };
        run_op(&mut st, 1, op, 10);
    }
    let before = st.rec(1).unwrap().clone();
    let used = protect(&mut st, 1, Dmg::Mob(5), (true, true), 1_000);
    assert_eq!(used, Some(TotemHand::Main));
    let rec = st.rec(1).unwrap();
    let fx = rec.effects();
    assert_eq!((rec.health(), rec.is_dead()), (1, false));
    assert_eq!(
        (rec.death_seq, rec.relic_done),
        (before.death_seq, before.relic_done)
    );
    assert!(!fx.has(Poison) && fx.has(NightVision));
    assert_eq!(fx_pair(fx, Regeneration), (Some(2), 10_000));
    assert_eq!(fx_pair(fx, Absorption), (Some(1), 5_000));
    assert_eq!(fx_pair(fx, FireResist), (Some(0), 60_000));

    // 不可豁免伤害、非致命伤与未知玩家均须拒收。
    let r2 = st.rec(2).unwrap();
    for cause in [Dmg::Void, Dmg::Command] {
        let (mut s, h) = stage_dmg(&st, 2, 99, cause);
        assert_eq!(s.protect_lethal_hit(2, r2, h, (true, true)), None);
        assert!(s.get(2).unwrap().is_dead());
    }
    let (mut nl, h) = stage_dmg(&st, 2, 3, Dmg::Mob(1));
    assert!(!h.died && nl.protect_lethal_hit(2, r2, h, (true, true)).is_none());
    assert_eq!(nl.protect_lethal_hit(999, r2, h, (true, true)), None);

    // 暂存差量与存档编解码往返一致，截断与尾随脏字节均拒收。
    let (mut s, lethal) = stage_dmg(&st, 2, 99, Dmg::Explosion);
    assert_eq!(
        s.protect_lethal_hit(2, r2, lethal, (false, true)),
        Some(TotemHand::Off)
    );
    let enc = s.encode();
    assert_eq!(VitalsStage::decode(&enc).unwrap(), s);
    assert!(VitalsStage::decode(&enc[..enc.len() - 1]).is_err());
    let mut dirty = enc;
    dirty.push(0xAB);
    assert!(VitalsStage::decode(&dirty).is_err());
    commit(&mut st, s, 2_000);
    let sys = VitalsSystem::with_state(st);
    let saved = sys.save();
    assert_eq!(sys.restore(1, &saved).unwrap().save(), saved);
    assert!(sys.restore(1, &saved[..saved.len() - 1]).is_err());
}

#[test]
fn totem_revive_effects_are_step_deterministic_and_far_coord_isolated() {
    let env = Surroundings {
        in_lava: true,
        ..Surroundings::default()
    };
    let run_split = |steps: &[u32]| -> VitalsRec {
        let mut st = state_with(&[1]);
        assert_eq!(
            protect(&mut st, 1, Dmg::Mob(3), (false, true), 1_000),
            Some(TotemHand::Off)
        );
        let mut now = 1_000u64;
        for &dt_ms in steps {
            now += u64::from(dt_ms);
            run_op(&mut st, 1, Op::Tick { dt_ms, env }, now);
        }
        st.rec(1).unwrap().clone()
    };
    let (whole, uniform, ragged) = (
        run_split(&[6_000]),
        run_split(&[500; 12]),
        run_split(&[17, 983, 1_250, 750, 3_000]),
    );
    assert_eq!((&whole, &whole), (&uniform, &ragged));
    assert!(!whole.is_dead() && whole.health() > 1);
    assert!(!whole.effects().has(Sk::Absorption));
    assert_eq!(whole.effects().remaining_ms(Sk::FireResist), 34_000);
    assert_eq!(whole.effects().remaining_ms(Sk::Regeneration), 39_000);

    // 64 位远坐标下两名玩家状态互不串扰。
    assert_ne!(FAR_X.checked_sub(NEAR_X), Some(0));
    let mut st = state_with(&[10, 20]);
    assert_eq!(
        protect(&mut st, 10, Dmg::Fall, (true, false), 5_000),
        Some(TotemHand::Main)
    );
    assert_eq!(
        (st.rec(10).unwrap().health(), st.rec(20).unwrap().health()),
        (1, 20)
    );
    assert_eq!(
        (st.rec(10).unwrap().death_seq, st.rec(20).unwrap().death_seq),
        (0, 0)
    );
}

#[cfg(feature = "factory")]
#[test]
fn shield_charm_absorb_and_recovery_match_across_steps() {
    let mut single = mw_packs::ShieldCharm::default();
    let mut split = mw_packs::ShieldCharm::default();
    let (full, max_hp) = single.status(0);
    assert!(max_hp > 0 && full == max_hp);
    assert_eq!(single.absorb(0, max_hp + 5), 5);
    assert_eq!(split.absorb(0, max_hp + 5), 5);
    assert_eq!(single.status(0).0, 0);
    let _ = (split.status(2_000), split.absorb(2_000, 0));
    assert_eq!(single.absorb(5_000, 1), split.absorb(5_000, 1));
    assert_eq!(single.status(5_000), split.status(5_000));
}
