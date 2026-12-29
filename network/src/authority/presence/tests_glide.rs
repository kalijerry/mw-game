//! 联机气动滑翔翼权威校验测试：防无翼加速、破损保护拒放宽、火箭窗口与撞墙伤害。

use super::tests_scenarios::{rig_from_blocks, ME, TICKET};
use super::*;
use crate::dimension::DimScope;
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_sandbox::glide::{wear_aero_glider, AERO_GLIDER_KEY};

fn setup_glider_rig(worn: bool, broken: bool) -> Result<super::tests_scenarios::Rig> {
    let floor: Vec<[Coord; 3]> = (-2..=2)
        .flat_map(|x| (-20..=2).map(move |z| [x, 0, z]))
        .collect();
    let mut rig = rig_from_blocks(&floor, [0.5, 10.0, 0.5])?;
    let (items, recipes) = mw_sandbox::builtin()?;
    let items = Arc::new(items);
    rig.st.players = crate::authority::players::Players::new(items.clone(), Arc::new(recipes));
    rig.st.admit_player(ME, None, [0.5, 10.0, 0.5], 0);
    let cfg = rig.st.life.vitals.state.config().clone();
    rig.st
        .life
        .vitals
        .state
        .insert(ME.0, mw_mod_vitals::VitalsRec::fresh(&cfg), 0);
    if worn {
        let mut core = rig.st.players.state.core(ME.0).unwrap().clone();
        let mut stack = ItemStack::new(items.id(AERO_GLIDER_KEY).unwrap(), 1);
        if broken {
            stack = wear_aero_glider(&items, stack, 9999, 1);
        }
        core.active_mut().armor.set(1, Some(stack));
        rig.st.players.state.insert(ME.0, core, 0);
    }
    Ok(rig)
}

#[test]
fn speed_above_walk_cap_requires_usable_aero_glider() -> Result<()> {
    let pose = |z| PlayerPose {
        feet: [0.5, 10.0, z],
        prone: true,
        ..Default::default()
    };

    // 未穿翼时位移 6.0 格（超出 0.2s * 22 = 4.4 格上限）应被拒绝（防加速外挂）。
    let mut bare = setup_glider_rig(false, false)?;
    bare.wait(100);
    bare.st.update_presence(
        &TICKET,
        &DimScope::main(),
        PlayerMove {
            lease: bare.lease,
            sequence: 1,
            pose: Some(pose(-5.5)),
        },
    )?;
    assert_eq!(bare.st.presence.0[&ME].pose.feet[2], 0.5);

    // 破损保护态的翼也不放宽限速。
    let mut broken = setup_glider_rig(true, true)?;
    broken.wait(100);
    broken.st.update_presence(
        &TICKET,
        &DimScope::main(),
        PlayerMove {
            lease: broken.lease,
            sequence: 1,
            pose: Some(pose(-5.5)),
        },
    )?;
    assert_eq!(broken.st.presence.0[&ME].pose.feet[2], 0.5);

    // 穿戴完好滑翔翼且放平滑翔态时，位移 6.0 格（低于 0.2s * 45 = 9.0 格上限）放行。
    let mut winged = setup_glider_rig(true, false)?;
    winged.wait(100);
    winged.st.update_presence(
        &TICKET,
        &DimScope::main(),
        PlayerMove {
            lease: winged.lease,
            sequence: 1,
            pose: Some(pose(-5.5)),
        },
    )?;
    assert!((winged.st.presence.0[&ME].pose.feet[2] + 5.5).abs() < 1e-4);

    // 超出气动上限（0.1s 内位移 12.0 格）仍被拒绝。
    winged.wait(100);
    winged.st.update_presence(
        &TICKET,
        &DimScope::main(),
        PlayerMove {
            lease: winged.lease,
            sequence: 2,
            pose: Some(pose(-17.5)),
        },
    )?;
    assert!((winged.st.presence.0[&ME].pose.feet[2] + 5.5).abs() < 1e-4);
    Ok(())
}

#[test]
fn sudden_stop_while_gliding_deals_wall_impact_damage() -> Result<()> {
    let mut rig = setup_glider_rig(true, false)?;
    let hp_before = rig.st.life.vitals.rec(ME.0).unwrap().health();
    rig.wait(100);
    // 先高速滑翔一步（约 30 格/秒）
    rig.st.update_presence(
        &TICKET,
        &DimScope::main(),
        PlayerMove {
            lease: rig.lease,
            sequence: 1,
            pose: Some(PlayerPose {
                feet: [0.5, 10.0, -2.5],
                prone: true,
                ..Default::default()
            }),
        },
    )?;
    rig.wait(100);
    // 撞墙骤停
    rig.st.update_presence(
        &TICKET,
        &DimScope::main(),
        PlayerMove {
            lease: rig.lease,
            sequence: 2,
            pose: Some(PlayerPose {
                feet: [0.5, 10.0, -2.5],
                prone: true,
                ..Default::default()
            }),
        },
    )?;
    let hp_after = rig.st.life.vitals.rec(ME.0).unwrap().health();
    assert!(
        hp_after < hp_before,
        "高速滑翔骤停撞墙应扣血: {hp_before} -> {hp_after}"
    );
    Ok(())
}
