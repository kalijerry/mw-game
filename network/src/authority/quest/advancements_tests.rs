//! 权威端进度里程碑与统计账本隔离性、播报幂等、睡眠区分与分片往返测试。

use super::advancements;
use crate::authority::state::AuthorityState;
use mw_packs::quests::{AdvEvent, AdvProgress, MoveKind, PlayerStats};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::PlayerId;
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
    assert_eq!(PlayerStats::decode_bytes(&s1.encode_bytes()).unwrap(), s1);
    assert_eq!(
        AdvProgress::decode_bytes(&adv1.encode_bytes()).unwrap(),
        adv1
    );
}
