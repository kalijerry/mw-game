//! 护盾边界与防线试炼/首领讨伐纯规则验收单测。

use mw_combat::trial::*;
use mw_combat::*;

#[test]
fn shield_getters_block_cost_and_regen_boundaries() {
    let mut s = Shield::new(10);
    assert_eq!((s.max(), s.raw_value(), s.is_raised()), (10, 10, false));
    assert!(!s.needs_release());
    assert_eq!(s.lowered_at_ms(), 0);
    s.raise(500).unwrap();
    assert!(s.is_raised());
    assert_eq!(s.value_at(50_000), 10);
    let out = s.block(3, (0, 1), (0, 1), 1_000);
    assert_eq!(
        out,
        BlockOutcome {
            blocked: 2,
            passed: 1,
            auto_lowered: true,
        }
    );
    assert!(!s.is_raised());
    assert!(s.needs_release());
    assert_eq!(s.lowered_at_ms(), 1_000);
    // 延迟回复边界：1000ms 延迟内为 0，满 1 秒回满到 max=10。
    assert_eq!(s.value_at(1_999), 0);
    assert_eq!(s.value_at(2_999), 0);
    assert_eq!(s.value_at(3_000), 10);
    assert_eq!(s.raise(3_000), Err(RaiseError::NeedsRelease));
    s.lower(3_500);
    // 已处于收起状态时再次 lower 不重置 lowered_at_ms。
    assert_eq!(s.lowered_at_ms(), 1_000);
    assert!(!s.needs_release());
    s.raise(3_500).unwrap();
    assert_eq!(s.raw_value(), 10);
}

#[test]
fn wave_advance_matches_between_single_jump_and_fragmented_steps() {
    let run = |steps: &[u64]| {
        let mut t = Trial::default();
        t.start([100, 64, -200], 1_000).unwrap();
        let mut events = Vec::new();
        for &ms in steps {
            events.extend(t.advance(42, ms));
        }
        (t, events)
    };
    let end = 1_000 + TRIAL_PREP_MS + TRIAL_WAVE_MS * 3;
    let (single, ev_single) = run(&[end]);
    let (stepped, ev_stepped) = run(&[
        1_001,
        3_999,
        4_000,
        4_001,
        15_000,
        24_000,
        44_000,
        end - 1,
        end,
    ]);
    assert_eq!(single, stepped);
    assert_eq!(ev_single, ev_stepped);
    assert!(matches!(single.phase(), TrialPhase::Boss { phase: 1, .. }));
    let boss_spawns: Vec<_> = ev_single
        .iter()
        .filter(|e| matches!(e, TrialEvent::SpawnRequested(o) if o.is_boss))
        .collect();
    assert_eq!(boss_spawns.len(), 1);
    let back = Trial::decode(&single.encode()).unwrap();
    assert_eq!(back, single);
}

#[test]
fn boss_phases_monotonic_and_reward_granted_once() {
    let mut t = Trial::default();
    let run1 = t.start([0, 0, 0], 0).unwrap();
    let evs = t.advance(7, TRIAL_PREP_MS + TRIAL_WAVE_MS * 3);
    let boss_order = evs
        .iter()
        .find_map(|e| match e {
            TrialEvent::SpawnRequested(o) if o.is_boss => Some(o.clone()),
            _ => None,
        })
        .unwrap();
    let boss_id = boss_order.entity_id;
    let max_hp = 120;
    // 直接跳到低血量触发 2、3 两阶段一次，共 1+2=3 名护卫。
    let p_ev = t.on_boss_hp(7, boss_id, 30, max_hp, 80_000);
    let phase_changes: Vec<_> = p_ev
        .iter()
        .filter_map(|e| match e {
            TrialEvent::BossPhaseChanged { phase, .. } => Some(*phase),
            _ => None,
        })
        .collect();
    assert_eq!(phase_changes, vec![2, 3]);
    let escorts = p_ev
        .iter()
        .filter(|e| matches!(e, TrialEvent::SpawnRequested(_)))
        .count();
    assert_eq!(escorts, 3);
    // 血量回升后再下降不会重复触发阶段转换或护卫。
    assert!(t.on_boss_hp(7, boss_id, 90, max_hp, 81_000).is_empty());
    assert!(t.on_boss_hp(7, boss_id, 20, max_hp, 82_000).is_empty());

    // 击败首领：首次通关含额外奖励，护卫列为清理项，重复移除不重复发奖。
    let win_ev = t.on_entity_removed(7, boss_id, 83_000);
    match &win_ev[..] {
        [TrialEvent::Cleared {
            run_id,
            first_clear,
            cleanup_ids,
            ..
        }] => {
            assert_eq!(*run_id, run1);
            assert!(*first_clear);
            // 3+5+7 名未清波次怪 + 1+2 名首领护卫，通关后统一列为清理项。
            let wave_total: usize = DEFAULT_WAVES.iter().map(|w| w.budget as usize).sum();
            assert_eq!(cleanup_ids.len(), wave_total + 3);
        }
        other => panic!("unexpected events: {other:?}"),
    }
    assert!(t.on_entity_removed(7, boss_id, 84_000).is_empty());
    assert!(t.first_clear_done());
    assert_eq!(t.first_clear_run_id(), Some(run1));
    let r1 = t.claim_reward(run1).unwrap();
    assert!(r1.first_clear);
    assert!(r1.items.iter().any(|(id, _)| id == "base:membrane"));
    // 重复领取及读档后领取均返回 None。
    assert!(t.claim_reward(run1).is_none());
    let mut loaded = Trial::decode(&t.encode()).unwrap();
    assert_eq!(loaded, t);
    assert!(loaded.claim_reward(run1).is_none());

    // 第二场通关不再发放首次通关额外奖励。
    let run2 = loaded.start([0, 0, 0], 100_000).unwrap();
    let evs2 = loaded.advance(7, 100_000 + TRIAL_PREP_MS + TRIAL_WAVE_MS * 3);
    let boss2 = evs2
        .iter()
        .find_map(|e| match e {
            TrialEvent::SpawnRequested(o) if o.is_boss => Some(o.entity_id),
            _ => None,
        })
        .unwrap();
    loaded.on_entity_removed(7, boss2, 200_000);
    let r2 = loaded.claim_reward(run2).unwrap();
    assert!(!r2.first_clear);
    assert!(!r2.items.iter().any(|(id, _)| id == "base:membrane"));
    assert!(loaded.claim_reward(run2).is_none());
}

#[test]
fn retreat_on_absence_cleans_entities_and_allows_restart() {
    let mut t = Trial::default();
    t.start([0, 0, 0], 0).unwrap();
    let spawn_ev = t.advance(9, TRIAL_PREP_MS);
    let wave1_count = spawn_ev
        .iter()
        .filter(|e| matches!(e, TrialEvent::SpawnRequested(_)))
        .count();
    assert_eq!(wave1_count, DEFAULT_WAVES[0].budget as usize);
    // 全员离场，宽限期内未撤退；恰满宽限撤退并清理全部波次怪。
    t.set_presence(0, 5_000);
    assert!(t.advance(9, 5_000 + TRIAL_LEAVE_GRACE_MS - 1).is_empty());
    let ev = t.advance(9, 5_000 + TRIAL_LEAVE_GRACE_MS);
    match &ev[..] {
        [TrialEvent::Failed {
            reason,
            at_ms,
            cleanup_ids,
            ..
        }] => {
            assert_eq!(*reason, FailReason::Retreated);
            assert_eq!(*at_ms, 5_000 + TRIAL_LEAVE_GRACE_MS);
            assert_eq!(cleanup_ids.len(), wave1_count);
        }
        other => panic!("unexpected events: {other:?}"),
    }
    assert!(t.entities().is_empty());
    assert!(t.rewards().is_empty());
    // 撤退后可重新开场。
    assert_eq!(t.start([10, 0, 10], 20_000).unwrap(), 2);
}

#[test]
fn decode_rejects_corrupted_trial_records() {
    let mut t = Trial::default();
    t.start([0, 0, 0], 0).unwrap();
    let mut bytes = t.encode();
    bytes[0] = 9;
    assert!(Trial::decode(&bytes).is_err());
    let good = t.encode();
    assert!(Trial::decode(&good[..good.len() - 1]).is_err());
    let mut extra = good;
    extra.push(0);
    assert!(Trial::decode(&extra).is_err());
}

#[test]
fn coord_far_from_origin_stays_within_arena_in_64bit() {
    let far: [mw_coord::Coord; 3] = [1_000_000_000_000, 64, -1_000_000_000_000];
    let mut t = Trial::default();
    t.start(far, 0).unwrap();
    assert!(t.in_arena(far));
    assert!(t.in_arena([far[0] + 32, far[1], far[2]]));
    assert!(!t.in_arena([far[0] + 33, far[1], far[2]]));
    let evs = t.advance(1, TRIAL_PREP_MS);
    for ev in evs {
        if let TrialEvent::SpawnRequested(o) = ev {
            assert!(t.in_arena(o.pos));
        }
    }
}
