//! 权威端进度里程碑与统计账本隔离性、播报幂等、睡眠区分与崩溃重放回归测试。

use super::advancements;
use crate::authority::handoff::{HandoffLog, Ledger as Receipts};
use crate::authority::handoff_replay::recover;
use crate::authority::state::AuthorityState;
use mw_journal::Handoff;
use mw_packs::quests::{AdvEvent, AdvProgress, MoveKind, PlayerStats};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::NameTable;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn test_state() -> AuthorityState {
    let world = ModuleSet::new().build(WorldConfig::default()).unwrap();
    let empty = Arc::new(NameTable::from_names(Vec::new()));
    AuthorityState::for_test(
        world,
        empty.clone(),
        empty,
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    )
}

#[test]
fn players_keep_isolated_stats_and_goals_broadcast_to_all() {
    let mut st = test_state();
    let p1 = PlayerId(1);
    let p2 = PlayerId(2);
    st.admit_player(p1, None, [0.5, 64.0, 0.5], 0);
    st.admit_player(p2, None, [4.5, 64.0, 0.5], 0);

    advancements::record_event(&mut st, p1, AdvEvent::Broke("log"));
    advancements::record_movement(&mut st, p1, MoveKind::Walk, 25_000, true);
    advancements::record_sleep(&mut st, p1, true);
    advancements::record_trade(&mut st, p1);
    advancements::record_event(&mut st, p1, AdvEvent::VisitedDim("base:cinder_rift"));
    // 再次进入炽隙不应重复播报。
    advancements::record_event(&mut st, p1, AdvEvent::VisitedDim("base:cinder_rift"));

    let (adv1, s1) = advancements::snapshot(&st, p1);
    let (adv2, s2) = advancements::snapshot(&st, p2);
    assert!(adv1.is_unlocked("base:first_log"));
    assert!(adv1.is_unlocked("base:enter_cinder_rift"));
    assert!(!adv2.is_unlocked("base:first_log"));
    assert!(!adv2.is_unlocked("base:enter_cinder_rift"));

    assert_eq!(s1.general.walk_mm, 25_000);
    assert_eq!(s1.general.jumps, 1);
    assert_eq!(s1.general.straw_bed_sleeps, 1);
    assert_eq!(s1.general.bed_sleeps, 0);
    assert_eq!(s1.general.trades, 1);
    assert!(s2.is_empty());

    // 全服播报对 p2 可见，且同一节点只广播一次。
    let batch = st.online.chat.poll_since(p2, 0, 16);
    assert_eq!(batch.messages.len(), 1);
    assert!(batch.messages[0].text.contains("踏入炽隙"));

    // 账本字节编码往返无损。
    assert_eq!(
        PlayerStats::decode_bytes(&s1.encode_bytes().unwrap()).unwrap(),
        s1
    );
    assert_eq!(
        AdvProgress::decode_bytes(&adv1.encode_bytes().unwrap()).unwrap(),
        adv1
    );
}

#[test]
fn stats_bumps_do_not_break_player_domain_journal_replay() {
    let dir = tempfile::tempdir().unwrap();
    let p = PlayerId(1);
    let mut live = test_state();
    live.storage.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    live.admit_player(p, None, [0.5, 64.0, 0.5], 0);
    let base_shard = live.players.dirty().unwrap()[0].0.clone();

    // 推进未进交接日志的统计计数，验证分片保存修订递增但日志稳定修订不动。
    let stable_before = live.players.stable_rev(p);
    advancements::record_movement(&mut live, p, MoveKind::Walk, 15_000, true);
    assert_eq!(live.players.stable_rev(p), stable_before);
    let after_stats_shard = live.players.dirty().unwrap()[0].0.clone();
    assert!(after_stats_shard.revision > base_shard.revision);
    assert_eq!(after_stats_shard.journal_rev, Some(stable_before));

    // 随后写入一条 PlayerDomain 交接日志，模拟写日志后、分片刷盘前崩溃。
    let stage = live.players.plan_give(p, "stone", 2).unwrap();
    let part = live.player_part(p, &stage).unwrap();
    live.log_parts(
        Receipts::Server,
        (p, OpId(10), 100, Digest(0)),
        Handoff::None,
        vec![part],
        &[],
    )
    .unwrap();

    // 重启后从含统计脏标的分片恢复并重放，修订必须严格匹配不报错。
    let mut recovered = test_state();
    recovered.storage.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    recovered.admit_player(p, Some(after_stats_shard), [0.5, 64.0, 0.5], 0);
    let rep = recover(&mut recovered, 0).unwrap();
    assert_eq!(rep.redone, 1);
    let stone = recovered.players.registry().id("stone").unwrap();
    assert_eq!(
        recovered.players.core(p).unwrap().active().inv.count(stone),
        2
    );
}

#[test]
fn advancement_xp_reward_replay_does_not_double_grant() {
    let dir = tempfile::tempdir().unwrap();
    let p = PlayerId(1);
    let mut live = test_state();
    live.storage.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    live.admit_player(p, None, [0.5, 64.0, 0.5], 0);

    // 模拟“节点已解锁但未发奖”已写入分片。
    let tree = live.story.quest.adv_tree.clone();
    live.players.with_advancements_mut(p, true, |a| {
        a.record(&tree, AdvEvent::Broke("log"), 100);
    });
    let unlocked_shard = live.players.dirty().unwrap()[0].0.clone();
    assert_eq!(unlocked_shard.progress.xp, 0);

    // settle() 把 Op::AwardXp 与 advancement_rewards 写入同一条交接日志。
    advancements::settle(&mut live, p);
    assert_eq!(live.players.core(p).unwrap().progress.xp, 10);
    let (adv_live, _) = advancements::snapshot(&live, p);
    assert!(adv_live.rewarded.contains("base:first_log"));

    // 崩溃后从“已解锁未发奖”旧分片恢复并重放，随后再次 settle() 不得重复发 XP。
    let mut recovered = test_state();
    recovered.storage.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    recovered.admit_player(p, Some(unlocked_shard), [0.5, 64.0, 0.5], 0);
    let rep = recover(&mut recovered, 0).unwrap();
    assert_eq!(rep.redone, 1);
    assert_eq!(recovered.players.core(p).unwrap().progress.xp, 10);
    advancements::settle(&mut recovered, p);
    assert_eq!(recovered.players.core(p).unwrap().progress.xp, 10);
    let (adv_rec, _) = advancements::snapshot(&recovered, p);
    assert!(adv_rec.rewarded.contains("base:first_log"));
    assert_eq!(adv_rec.reward_rev, 1);
}
