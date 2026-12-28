//! 万象仪只认服务端记的背包：没有的人飞不快、照样摔伤；空中丢下不摔伤。
use super::tests_scenarios::{rig_from_blocks, Rig, ME, TICKET};
use super::*;
use crate::dimension::DimScope;
use mw_coord::Coord;

fn rig(start: [f64; 3]) -> Result<Rig> {
    let floor: Vec<[Coord; 3]> = (-2..=2)
        .flat_map(|x| (-2..=2).map(move |z| [x, 0, z]))
        .collect();
    let mut rig = rig_from_blocks(&floor, start)?;
    rig.st.admit_player(ME, None, Default::default(), 0);
    let cfg = rig.st.life.vitals.state.config().clone();
    let fresh = mw_mod_vitals::VitalsRec::fresh(&cfg);
    rig.st.life.vitals.state.insert(ME.0, fresh, 0);
    Ok(rig)
}

fn give(rig: &mut Rig) -> Result<()> {
    rig.st.players.give(ME, mw_omni::ITEM, 1, 0)?;
    Ok(())
}

fn go(rig: &mut Rig, sequence: u64, feet: [f64; 3]) -> Result<Presence> {
    rig.wait(200);
    let pose = PlayerPose {
        feet,
        ..Default::default()
    };
    let input = PlayerMove {
        lease: rig.lease,
        sequence,
        pose: Some(pose),
    };
    rig.st.update_presence(&TICKET, &DimScope::main(), input)
}

/// 从 9 格一路报到地面，走到 `drop_at` 时把万象仪丢掉；返回最后的生命。
fn fall(carried: bool, drop_at: Option<f64>) -> Result<u32> {
    let mut rig = rig([0.5, 9.0, 0.5])?;
    if carried {
        give(&mut rig)?;
    }
    for (sequence, y) in (1..).zip([8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0]) {
        if drop_at == Some(y) {
            let item = rig.st.players.registry().id(mw_omni::ITEM).unwrap();
            let mut core = rig.st.players.state.core(ME.0).unwrap().clone();
            assert_eq!(core.survival.inv.count(item), 1);
            core.survival.inv.remove(item, 1);
            rig.st.players.state.insert(ME.0, core, 0);
        }
        go(&mut rig, sequence, [0.5, y, 0.5])?;
    }
    Ok(rig.st.life.vitals.rec(ME.0).map(|r| r.health()).unwrap())
}

#[test]
fn carrying_it_or_losing_it_mid_air_never_hurts() -> Result<()> {
    assert!(fall(false, None)? < 20);
    assert_eq!(fall(true, None)?, 20);
    assert_eq!(fall(true, Some(5.0))?, 20);
    Ok(())
}

#[test]
fn only_a_holder_may_move_at_flight_speed() -> Result<()> {
    // 0.2 秒升 8 格：步行限速远远不够，飞行上限够。
    for carried in [false, true] {
        let mut rig = rig([0.5, 1.0, 0.5])?;
        if carried {
            give(&mut rig)?;
        }
        go(&mut rig, 1, [0.5, 1.0, 0.5])?;
        let seen = go(&mut rig, 2, [0.5, 9.0, 0.5])?;
        assert_eq!(seen.pose.feet[1] > 8.0, carried, "carried {carried}");
    }
    Ok(())
}

#[test]
fn the_item_places_its_block_and_breaking_gives_it_back() -> Result<()> {
    let rig = rig([0.5, 1.0, 0.5])?;
    let blocks = crate::authority::new_world::full_registry().map_err(anyhow::Error::msg)?;
    let items = rig.st.players.registry();
    let block = mw_sandbox::mapping::block_for_item(&blocks, mw_omni::ITEM);
    assert_eq!(block.as_deref(), Some(mw_sandbox::omni::OMNI_BLOCK));
    let back = mw_sandbox::mapping::drop_for_block(items, mw_sandbox::omni::OMNI_BLOCK);
    assert_eq!(back.as_deref(), Some(mw_omni::ITEM));
    Ok(())
}
