//! 旧单机环记录恢复与提示下发的定向单测。
use super::super::tests_aboard::rig;
use super::super::*;
use crate::dimension::DimScope;
use mw_session::PlayerId;
use mw_space_store::SpaceKey;

const TICKET: [u8; 32] = [21; 32];
const ME: PlayerId = PlayerId(1);

#[test]
fn restore_legacy_ring_keeps_unmatched_and_tells_only_restored() -> Result<()> {
    let mut rig = rig(&[], &[])?;
    assert!(rig.ride([0.0; 3])?);
    let active = rig.st.presence.0[&ME].pose.aboard.unwrap();
    let sp = SpaceKey(active.space);
    let missing = SpaceKey(9999);
    let carried = mw_player::Carried {
        pos: glam::DVec3::from_array(active.feet.map(f64::from)),
        previous: glam::DVec3::from_array(active.feet.map(f64::from)),
        vel: glam::Vec3::new(1.5, 0.25, -0.5),
        look: mw_player::Look {
            yaw: 0.3,
            pitch: 0.0,
        },
    };
    let saved_p = mw_space_walk::SavedRingPlayer::from_carried(carried);

    // 未命中（空间不存在）时不得弹出丢弃，也不得下发提示。
    rig.st.leave(ME);
    rig.st.decks.saved_players.clear();
    rig.st
        .decks
        .legacy
        .insert_for_test(missing, saved_p.clone(), Some("missing notice".into()));
    let _ = rig
        .st
        .update_presence(&TICKET, &DimScope::main(), PlayerMove::default())?;
    assert!(
        rig.st.decks.legacy.players.contains_key(&missing),
        "未命中时不得丢弃"
    );
    assert!(rig.st.decks.untold(ME).is_none());

    // 命中可用环时恢复附着与速度，仅向被恢复玩家下发一次提示并消费该条记录。
    rig.st.leave(ME);
    rig.st
        .decks
        .legacy
        .insert_for_test(sp, saved_p, Some("low spin notice".into()));
    let join = rig
        .st
        .update_presence(&TICKET, &DimScope::main(), PlayerMove::default())?;
    assert_eq!(join.pose.aboard.map(|a| a.space), Some(active.space));
    assert_eq!(rig.st.decks.untold(ME).as_deref(), Some("low spin notice"));
    assert!(!rig.st.decks.legacy.players.contains_key(&sp));
    assert!(!rig
        .st
        .decks
        .legacy
        .notices
        .iter()
        .any(|n| n == "low spin notice"));
    Ok(())
}
