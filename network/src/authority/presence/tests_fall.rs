//! 单点上报也要算落差：网络顺畅时客户端常常一次只报一步。
use super::tests_scenarios::{rig_from_blocks, ME, TICKET};
use super::*;
use crate::dimension::DimScope;
use mw_coord::Coord;

#[test]
fn falling_hurts_when_every_step_arrives_on_its_own() -> Result<()> {
    let floor: Vec<[Coord; 3]> = (-2..=2)
        .flat_map(|x| (-2..=2).map(move |z| [x, 0, z]))
        .collect();
    let mut rig = rig_from_blocks(&floor, [0.5, 9.0, 0.5])?;
    // 进场补上玩家和体征，扣血才有地方记。
    rig.st.admit_player(ME, None, Default::default(), 0);
    let cfg = rig.st.life.vitals.state.config().clone();
    rig.st
        .life
        .vitals
        .state
        .insert(ME.0, mw_mod_vitals::VitalsRec::fresh(&cfg), 0);
    for (sequence, y) in (1..).zip([8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0]) {
        rig.wait(200);
        let pose = PlayerPose {
            feet: [0.5, y, 0.5],
            ..Default::default()
        };
        let input = PlayerMove {
            lease: rig.lease,
            sequence,
            pose: Some(pose),
        };
        rig.st.update_presence(&TICKET, &DimScope::main(), input)?;
    }
    let health = rig.st.life.vitals.rec(ME.0).map(|r| r.health());
    assert!(health.is_some_and(|h| h < 20), "血量 {health:?}");
    Ok(())
}
