//! 服务端忙不过来时不把排队的玩家算掉线；刚进世界就被挪走时，旧位置的路作废。
use super::tests_path::{rig, Rig, ME};
use super::*;
use std::time::Duration;

#[test]
fn a_busy_server_does_not_drop_players_still_in_the_queue() -> Result<()> {
    let mut rig = rig(&[])?;
    let later = |rig: &mut Rig, ms| rig.st.server.started -= Duration::from_millis(ms);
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
    rig.st.server.started -= Duration::from_millis(BACKLOG_MS + LEASE_MS + 1_000);
    rig.st.expire_players();
    assert!(!rig.st.presence.has_lease(ME));
    Ok(())
}

/// 一段路都没收到就被挪走（刚进世界就重生或传送）：从旧位置走起的那段同样作废。
#[test]
fn a_move_before_the_first_path_discards_it_too() -> Result<()> {
    let mut rig = rig(&[])?;
    rig.wait(1000);
    assert!(rig.st.place_player(ME, [5.5, 1., 1.5]));
    let stale = rig.steps(&[[1.5, 1., 1.5], [1.7, 1., 1.5]]);
    let seen = rig.send(stale, false);
    assert_eq!((seen.turn, seen.pose.feet), (1, [5.5, 1., 1.5]));
    Ok(())
}
