//! 服务端忙不过来时，上报还排着队的玩家不算掉线。
use super::tests_path::{rig, Rig, ME};
use super::*;
use std::time::Duration;

#[test]
fn a_busy_server_does_not_drop_players_still_in_the_queue() -> Result<()> {
    let mut rig = rig(&[])?;
    let later = |rig: &mut Rig, ms| rig.st.started -= Duration::from_millis(ms);
    rig.st.heard_everyone();
    // 请求一直排着队，时间早过了租约：上报可能就在队里，不算掉线。
    later(&mut rig, LEASE_MS + 1_000);
    rig.st.expire_players();
    assert!(rig.st.presence.has_lease(ME));
    // 队里的都处理完了还是没有他的，才算。
    rig.st.heard_everyone();
    rig.st.expire_players();
    assert!(!rig.st.presence.has_lease(ME));
    Ok(())
}

#[test]
fn a_server_that_never_catches_up_still_drops_players() -> Result<()> {
    let mut rig = rig(&[])?;
    rig.st.heard_everyone();
    rig.st.started -= Duration::from_millis(BACKLOG_MS + LEASE_MS + 1_000);
    rig.st.expire_players();
    assert!(!rig.st.presence.has_lease(ME));
    Ok(())
}
