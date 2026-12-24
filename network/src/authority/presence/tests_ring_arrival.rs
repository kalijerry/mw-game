//! 传送与大环：落在环的重力范围里就跟着环走，落在外面或主世界的地面上就不跟；别的维度推进时环上的人不受影响。
use super::tests_aboard::rig;
use super::*;
use crate::authority::TerrainModule;
use crate::dimension::DimensionId;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_world::NameTable;

const TICKET: [u8; 32] = [21; 32];
const ME: PlayerId = PlayerId(1);
const NEAR: [f64; 3] = [-10.5, 3.0, 2.5];

#[test]
fn a_teleport_out_of_the_field_takes_the_rider_off() -> Result<()> {
    let mut rig = rig(&[], &[])?;
    assert!(rig.ride([0.0; 3])?);
    let to = [-10.5, 42.0, 2.5];
    assert!(rig.st.teleport_player(ME, &TICKET, to));
    rig.wait(500);
    assert_eq!(rig.feet(), to);
    assert!(rig.st.presence.0[&ME].pose.aboard.is_none());
    Ok(())
}

#[test]
fn a_teleport_onto_the_ring_rides_along_at_rest() -> Result<()> {
    let mut rig = rig(&[], &[])?;
    assert!(rig.st.teleport_player(ME, &TICKET, NEAR));
    let on = rig.st.presence.0[&ME].pose.aboard.expect("站到环上");
    assert_eq!(on.space, rig.space);
    let landed = rig.feet();
    let off = (0..3)
        .map(|i| (landed[i] - NEAR[i]).abs())
        .fold(0.0, f64::max);
    assert!(off < 0.01, "落点没有挪：{landed:?}");
    rig.wait(1000);
    let gone = (0..3)
        .map(|i| (rig.feet()[i] - NEAR[i]).powi(2))
        .sum::<f64>();
    assert!(gone.sqrt() > 2.0, "环带着人走：{gone}");
    let at: [f32; 3] = std::array::from_fn(|i| on.feet[i] - rig.start[i]);
    assert!(rig.ride(at)?, "站着不动被采纳，不会拉回");
    Ok(())
}

#[test]
fn standing_on_world_ground_beside_the_ring_stays_in_the_world() -> Result<()> {
    let mut rig = rig(&[[-11, 2, 2]], &[])?;
    assert!(rig.st.teleport_player(ME, &TICKET, NEAR));
    assert!(rig.st.presence.0[&ME].pose.aboard.is_none());
    rig.wait(500);
    assert_eq!(rig.feet(), NEAR);
    Ok(())
}

#[test]
fn stepping_another_dimension_keeps_ring_riders_aboard() -> Result<()> {
    let mut rig = rig(&[], &[])?;
    assert!(rig.ride([0.0; 3])?);
    let orbit = DimensionId::parse("base:orbit").unwrap();
    let names = NameTable::from_names(vec!["base:air".into(), "base:stone".into()]);
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(names, Default::default()));
    let world = set.build(WorldConfig::default()).unwrap();
    rig.st
        .add_extra_dim_for_test(orbit.clone(), world, Default::default());
    rig.st.in_dim(&orbit, |st| st.step_fleet())??;
    let kept = rig.st.presence.0[&ME].pose.aboard;
    assert!(kept.is_some_and(|a| a.space == rig.space), "{kept:?}");
    Ok(())
}
