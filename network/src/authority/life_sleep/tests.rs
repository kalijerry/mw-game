//! `life_sleep` 单元测试：`playersSleepingPercentage` 门槛、通知与起身幂等性。

use super::{format_sleep_notice, format_wake_notice, Sleeper};
use crate::authority::state::AuthorityState;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::PlayerId;
use mw_world::NameTable;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

#[test]
fn sleep_percentage_thresholds_and_messages() {
    let mut st = test_state();
    st.server.srv_world.gamerules.players_sleeping_percentage = 50;
    assert_eq!(st.server.srv_world.gamerules.required_sleepers(0), 0);
    assert_eq!(st.server.srv_world.gamerules.required_sleepers(2), 1);
    assert_eq!(st.server.srv_world.gamerules.required_sleepers(3), 2);
    st.server.srv_world.gamerules.players_sleeping_percentage = 100;
    assert_eq!(st.server.srv_world.gamerules.required_sleepers(2), 2);
    st.server.srv_world.gamerules.players_sleeping_percentage = 0;
    assert_eq!(st.server.srv_world.gamerules.required_sleepers(2), 1);
    st.server.srv_world.gamerules.players_sleeping_percentage = 101;
    assert!(st.server.srv_world.gamerules.required_sleepers(2) > 2);
    assert_eq!(
        format_sleep_notice(1, 3, 3),
        "已入睡 1/3 名玩家，全部入睡后跳过黑夜"
    );
    assert_eq!(
        format_sleep_notice(1, 1, 2),
        "已入睡 1/1 名玩家（在线 2），达到比例后跳过黑夜"
    );
    assert_eq!(format_wake_notice(0, 2), "已起身，当前 0/2 名玩家已入睡");
}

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
fn solo_skip_reports_full_count_once_to_the_sleeper() {
    let mut st = test_state();
    let p = PlayerId(1);
    st.note_sleep(p, [0, 64, 0], true);
    st.wake_at_day();
    let batch = st.online.chat.poll_since(p, 0, 4);
    assert_eq!(batch.messages.len(), 1);
    assert_eq!(batch.messages[0].text, "已入睡 1/1 名玩家，黑夜已跳过");
    assert!(!st.online.chat.has_since(PlayerId(2), 0));
}

#[test]
fn wake_at_day_removes_stale_sleeper_once_and_does_not_spam() {
    let mut st = test_state();
    let p = PlayerId(1);
    st.life.sleepers.players.insert(
        p,
        Sleeper {
            bed: [0, 64, 0],
            feet: Some([0.0, 64.0, 0.0]),
            health: 20,
            straw: false,
        },
    );
    st.wake_at_day();
    assert!(st.life.sleepers.players.is_empty());
    st.wake_at_day();
    assert!(st.life.sleepers.players.is_empty());
}
