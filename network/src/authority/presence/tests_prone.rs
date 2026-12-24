//! 匍匐和放平游泳的核对：一格高的洞趴着能过，站着过不去，也不能在里面起身。
use super::tests_path::{rig, Rig, ME};
use super::*;
use mw_wire::PathStep;

/// x = 3..=5 离地一格高有顶。
fn tunnel() -> Result<Rig> {
    rig(&[[3, 2, 1], [4, 2, 1], [5, 2, 1]])
}

/// 从 x = 2.4 走到隧道深处，每步 0.3 格。
fn inward(rig: &mut Rig, prone: bool) -> Vec<PathStep> {
    let way: Vec<_> = [1.8, 2.1, 2.4, 2.7, 3.0, 3.3, 3.6, 3.9]
        .map(|x| [x, 1., 1.5])
        .into();
    let mut steps = rig.steps(&way);
    for s in &mut steps {
        s.pose.prone = prone;
    }
    steps
}

#[test]
fn a_prone_player_walks_under_a_one_block_roof() -> Result<()> {
    let mut rig = tunnel()?;
    rig.wait(2000);
    let steps = inward(&mut rig, true);
    let reply = rig.send(steps, false);
    assert_eq!((reply.pose.feet[0], reply.pose.prone), (3.9, true));
    Ok(())
}

#[test]
fn standing_is_stopped_at_the_mouth_and_cannot_stand_up_inside() -> Result<()> {
    let mut rig = tunnel()?;
    rig.wait(2000);
    let steps = inward(&mut rig, false);
    let reply = rig.send(steps, false);
    assert!(reply.pose.feet[0] < 2.8, "{:?}", reply.pose.feet);

    let mut rig = tunnel()?;
    rig.wait(2000);
    let steps = inward(&mut rig, true);
    rig.send(steps, false);
    rig.wait(200);
    let up = rig.steps(&[[3.9, 1., 1.5]]);
    let reply = rig.send(up, false);
    assert!(reply.pose.prone, "顶太矮，不认起身");
    assert!(rig.st.presence.0[&ME].pose.prone);
    Ok(())
}
