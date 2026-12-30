//! 首领事件、劫掠状态与战斗试炼在 `mw-play` 层的接线集成测试：
//! 覆盖主线/战斗 HUD 与奖励账本交互、异常请求拒收、步长无关确定性及 64 位 `Coord` 远坐标隔离。
//! 无墙钟、无线程、无文件 I/O、无 `unsafe`。

use mw_play::{
    has_factory_pack_id, MainlineHudState, MainlineSnapshotInput, MainlineVictorySummary,
    PackConfig, VoxelGame,
};
use mw_stream::StreamConfig;
use mw_village::{day_window, OfferBook, VillageState, MAX_HERO_LEVEL, OFFERS_JSON};
use mw_vitals::{DamageSource, StatusKind};
use mw_world::{environment::DEFAULT_DAY_MS, BlockPos, Chunk, ChunkPos, ChunkSource, Coord};
use std::sync::Arc;

const FAR_X: Coord = 1_i64 << 42;
const FAR_Y: Coord = 64;
const FAR_Z: Coord = -(1_i64 << 42);

struct EmptyChunks;

impl ChunkSource for EmptyChunks {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

fn open_sandbox_remote() -> VoxelGame {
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

fn snap(act: u8, active: bool, hp: u32, crystals: u8, victory: bool) -> MainlineSnapshotInput {
    MainlineSnapshotInput {
        act,
        sanctum_hint: if act == 3 {
            "NE 280m".into()
        } else {
            String::new()
        },
        pedestals_lit: if act >= 3 { 4 } else { 0 },
        boss_active: active,
        boss_hp: hp,
        boss_max_hp: if act == 4 { 240 } else { 0 },
        crystals_alive: crystals,
        victory,
    }
}

#[test]
fn mainline_boss_hud_shield_and_victory_popup_contract() {
    let mut game = open_sandbox_remote();
    assert!(game.is_pure_base_mainline());
    assert!(!has_factory_pack_id(["waypoints", "claims", "diet"]));
    assert!(has_factory_pack_id(["machine", "power"]));
    assert!(!game.mainline_hud().active());
    assert!(!game.mainline_hud().boss_shielded());
    assert_eq!(game.take_mainline_victory_popup(), None);

    // 推进至第四幕：护盾晶柱存活期间判定受护盾保护，全部击破后解除。
    assert!(!game.apply_remote_mainline(snap(1, false, 0, 0, false), None));
    assert!(game.mainline_hud().active());
    assert!(!game.apply_remote_mainline(snap(4, true, 240, 4, false), None));
    assert!(game.mainline_hud().boss_shielded());
    assert!(!game.apply_remote_mainline(snap(4, true, 120, 0, false), None));
    assert!(!game.mainline_hud().boss_shielded());

    // 首次通关弹窗只触发一次，重复轮询不再重弹。
    let summary = MainlineVictorySummary {
        clear_ms: 95_000,
        death_count: 1,
        clear_count: 1,
    };
    assert!(game.apply_remote_mainline(snap(4, false, 0, 0, true), Some(summary)));
    assert_eq!(game.take_mainline_victory_popup(), Some(summary));
    assert_eq!(game.take_mainline_victory_popup(), None);
    assert!(!game.apply_remote_mainline(snap(4, false, 0, 0, true), Some(summary)));

    // 预置与显式标记已展示均应抑制弹窗，同时保留汇总快照。
    let mut seeded = MainlineHudState::default();
    seeded.seed_victory_shown(true);
    assert!(!seeded.apply_snapshot(snap(4, false, 0, 0, true), Some(summary)));
    assert_eq!(seeded.take_victory_popup(), None);
    assert_eq!(seeded.summary, Some(summary));
    let mut marked = open_sandbox_remote();
    marked.mark_mainline_victory_shown();
    assert!(!marked.apply_remote_mainline(snap(4, false, 0, 0, true), Some(summary)));
    assert_eq!(marked.take_mainline_victory_popup(), None);
}

#[test]
fn remote_status_boss_raid_effects_reject_bad_lines_and_preserve_far_coords() {
    let mut game = open_sandbox_remote();
    use StatusKind::*;
    let boss_effects = [
        (Wither, 1_u8, 6_000_u64),
        (Darkness, 0, 8_000),
        (BadOmen, 0, 12_000),
        (RaidOmen, 0, 10_000),
        (TrialOmen, 1, 15_000),
        (HeroOfVillage, 2, 20_000),
        (ConduitPower, 0, 9_000),
        (Haste, 1, 7_000),
    ];

    let (fx, fy, fz) = (FAR_X * 1_000, FAR_Y * 1_000, FAR_Z * 1_000);
    let mut payload = String::from("18 15000\nstandard 18\n");
    for (kind, amp, ms) in boss_effects {
        payload.push_str(&format!("effect {} {amp} {ms}\n", kind.code()));
    }
    // 异常与无效行须被静默拒收，不得污染合法状态。
    payload.push_str(&format!(
        "effect 255 0 5000\neffect {} 0 0\neffect {} 0 5000 extra\n\
         hurt badseq mob 5 0 0 0 0 0 0 0\nhurt 4 mob 2 0 0 0 1 {fx} {fy} {fz}\n",
        StatusKind::Wither.code(),
        StatusKind::Haste.code(),
    ));
    game.apply_remote_status(&payload);
    let views = game.status_effects_view();
    assert_eq!(views.len(), boss_effects.len());
    for (kind, amp, ms) in boss_effects {
        let e = views.iter().find(|v| v.code == kind.code()).unwrap();
        assert_eq!(
            (e.amplifier, e.remaining_ms, e.negative),
            (amp, ms, kind.is_negative())
        );
    }
    assert_eq!(game.vitals_view().health, 18);

    // 空白帧不得清空已有状态；重复低序号 hurt 须去重，新序号正常更新生命。
    game.apply_remote_status("   \n  ");
    assert_eq!(game.status_effects_view().len(), boss_effects.len());
    let next = format!(
        "14 15000\nstandard 14\nhurt 4 mob 99 0 0 0 1 {fx} {fy} {fz}\n\
         hurt 5 mob 4 0 0 0 1 {} {fy} {}\n",
        (FAR_X + 3) * 1_000,
        (FAR_Z - 2) * 1_000
    );
    game.apply_remote_status(&next);
    assert_eq!(game.vitals_view().health, 14);
    assert!(game.status_effects_view().is_empty());

    let death = game.remote_death(Some([FAR_X, FAR_Y, FAR_Z]), DamageSource::Void);
    assert_eq!(death.relic, Some(BlockPos::new(FAR_X, FAR_Y, FAR_Z)));
    assert!(game.vitals_view().dead);
}

#[test]
fn village_hero_discount_rejects_bad_requests_and_is_deterministic() {
    let (items, _) = mw_sandbox::builtin().expect("sandbox items");
    let book = OfferBook::from_json(OFFERS_JSON).expect("base village offers");
    for offer in book.all() {
        assert!(items.id(&offer.item).is_some());
    }

    let mut va = VillageState::default();
    va.coins = 100;
    let mut vb = va.clone();
    va.settle(1, [FAR_X, FAR_Y, FAR_Z]);
    vb.settle(1, [FAR_X, FAR_Y, FAR_Z]);
    let prof = va.member(1).expect("settled villager").resident.profession;

    let buy_offer = book
        .offers_for(prof, 1, 0, 1)
        .into_iter()
        .find(|o| o.side == mw_village::Side::Buy)
        .expect("villager buy offer")
        .id
        .clone();
    let (day, slot) = day_window(1_000, DEFAULT_DAY_MS);

    let base_q = va
        .quote_at(&book, 1, &buy_offer, 1, 0, day, slot, 1_000)
        .expect("base quote");
    assert_eq!(base_q.discount_permille, 0);

    // 异常请求拒收：未知村民、未知货单、零手数均不得改变工分与账本。
    for (id, off, qty) in [
        (999, buy_offer.as_str(), 1),
        (1, "base:missing", 1),
        (1, buy_offer.as_str(), 0),
    ] {
        assert!(va
            .quote_at(&book, id, off, qty, 0, day, slot, 1_000)
            .is_err());
    }
    assert_eq!(va.coins, 100);

    // 授予超上限等级的村落英雄会被钳制至 MAX_HERO_LEVEL，到期后失效。
    va.grant_hero(u8::MAX, 5_000);
    vb.grant_hero(MAX_HERO_LEVEL, 5_000);
    assert_eq!(va.hero_level(1_000), MAX_HERO_LEVEL);
    assert_eq!((va.hero_level(5_000), va.hero_level(9_000)), (0, 0));

    let qa = va
        .quote_at(&book, 1, &buy_offer, 1, 0, day, slot, 1_000)
        .unwrap();
    let qb = vb
        .quote_at(&book, 1, &buy_offer, 1, 0, day, slot, 1_000)
        .unwrap();
    assert_eq!(qa, qb);
    assert!(qa.discount_permille < 0 && qa.coins <= base_q.coins);

    assert!(va.try_commit(&book, 1, &qa).is_ok());
    assert!(vb.try_commit(&book, 1, &qb).is_ok());
    assert_eq!(va.coins, vb.coins);
}

#[cfg(feature = "combat")]
#[test]
fn combat_trial_boss_reward_and_step_determinism_at_far_coords() {
    use mw_mod_combat::trial::{
        TrialEvent, TrialPhase, CLEAR_REWARD, FIRST_CLEAR_BONUS, TRIAL_BOSS_BASE_HP, TRIAL_PREP_MS,
        TRIAL_WAVE_MS,
    };
    use mw_mod_combat::CombatSystem;
    use mw_runtime::System;

    let cmd = |sys: &mut CombatSystem, now: u64, text: &str| {
        sys.command(now, text.as_bytes()).expect(text);
    };

    let mut a = CombatSystem::new(42).expect("combat sys a");
    let mut b = CombatSystem::new(42).expect("combat sys b");
    let start_cmd = format!("trial_start {FAR_X} {FAR_Y} {FAR_Z} 0");
    cmd(&mut a, 0, &start_cmd);
    cmd(&mut b, 0, &start_cmd);
    // 重复开启活跃试炼须被拒收，不破坏当前场次。
    assert!(a.command(100, start_cmd.as_bytes()).is_err());
    assert!(a.command(100, b"trial_claim 999").is_ok());
    assert_eq!(a.claim_trial_reward(999), None);

    // 步长无关确定性：一次性推进 vs 多小步推进状态与事件完全一致。
    let ev_a = a.advance_trial(TRIAL_PREP_MS);
    let mut ev_b = Vec::new();
    for step in [500, 1_000, 1_500, 2_000, 2_500, TRIAL_PREP_MS] {
        ev_b.extend(b.advance_trial(step));
    }
    assert_eq!(ev_a, ev_b);
    assert_eq!(a.view().trial.phase(), b.view().trial.phase());
    assert!(matches!(
        a.view().trial.phase(),
        TrialPhase::Wave { index: 1, .. }
    ));

    // 推进全部波次直至首领降临，并确认远坐标实体落位。
    let mut now = TRIAL_PREP_MS;
    for _ in 0..8 {
        if a.view().trial.boss_id().is_some() {
            break;
        }
        now += TRIAL_WAVE_MS;
        a.advance_trial(now);
    }
    let boss_id = a.view().trial.boss_id().expect("boss should spawn");
    let boss_pos = a.view().enemies.get(&boss_id).expect("boss entity").pos;
    assert!((boss_pos[0] - FAR_X).abs() <= 64 && (boss_pos[2] - FAR_Z).abs() <= 64);

    // 击破首领并校验通关奖励账本的幂等领取（二次领取返回 None）。
    let hit = format!("hit {boss_id} {TRIAL_BOSS_BASE_HP}");
    cmd(&mut a, now + 100, &hit);
    if matches!(a.view().trial.phase(), TrialPhase::Boss { .. }) {
        let rem = a.view().enemies.get(&boss_id).map_or(0, |e| e.fighter.hp);
        cmd(&mut a, now + 200, &format!("hit {boss_id} {rem}"));
    }
    let victory = matches!(
        a.view().trial.phase(),
        TrialPhase::Victory {
            run_id: 1,
            first_clear: true,
            ..
        }
    );
    assert!(victory);
    let reward = a.claim_trial_reward(1).expect("first clear reward");
    assert_eq!(a.claim_trial_reward(1), None);
    for &(item, qty) in CLEAR_REWARD.iter().chain(FIRST_CLEAR_BONUS.iter()) {
        assert!(reward.items.iter().any(|(k, v)| k == item && *v >= qty));
    }
    assert!(ev_a
        .iter()
        .any(|e| matches!(e, TrialEvent::WaveStarted { .. })));

    // 无活跃战斗包时，纯底座 `combat_hud_view` 与 `combat_victory_summary` 安全返回 None。
    let game = open_sandbox_remote();
    assert_eq!(game.combat_hud_view(None, None), None);
    assert_eq!(game.combat_victory_summary(), None);
}
