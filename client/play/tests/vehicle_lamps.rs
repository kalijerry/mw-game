//! 车船灯光跟随局部网格。用联机客户端收车身和姿态，不需要图形设备。
#![cfg(feature = "factory")]

mod rig_yard;

use mw_fleet::{BlockUpdate, Heading, VehicleBlocks, VehicleFrame, VehicleView, CORE, WHEEL};
use mw_motion::{Pose, Quat};
use mw_play::{spaces::SpaceFrame, VoxelGame};
use mw_world::BlockPos;

fn body(lit: bool) -> VehicleBlocks {
    // 灯和单独绘制的车轮在同一区块，核心在相邻区块。
    let mut cells = vec![([0, 0, 0], 0), ([-1, 0, 0], 1), ([-2, 0, 0], 2)];
    if lit {
        cells.push(([-1, 1, 0], 3));
    }
    VehicleBlocks {
        names: [CORE, "base:stone", WHEEL, "base:lantern"]
            .map(String::from)
            .to_vec(),
        cells,
    }
}

fn draw(game: &mut VoxelGame, step: u64, revision: u64, lit: Option<bool>) -> SpaceFrame {
    let t = step as f64;
    let pose = Pose {
        at: [8.0 + t * 0.1, 12.0, 8.0],
        turn: Quat::about([0., 1., 0.], t * 0.05),
        velocity: [0.; 3],
        spin: [0.; 3],
    };
    game.apply_remote_vehicles(&VehicleFrame {
        now_ms: 1000 + step * 50,
        dim: "base:overworld".into(),
        vehicles: vec![VehicleView {
            key: 1,
            revision,
            core: Some([0; 3]),
            heading: Heading::North,
            driver: None,
            levers: [0.; 3],
            pose,
            blocks: lit.map(|lit| BlockUpdate::whole(revision, body(lit))),
            telemetry: None,
        }],
        ..Default::default()
    });
    game.frame(&Default::default(), 0.05);
    game.space_draws(game.player().body.pos, 256.)
        .frames
        .into_iter()
        .find(|frame| frame.id.0 == 1)
        .expect("车在视距内")
}

#[test]
fn lamps_update_with_the_hull_but_not_with_the_pose() {
    let mut yard = rig_yard::Yard::new(BlockPos::new(8, 4, 8));
    yard.show();
    let game = &mut yard.view;
    let unlit = draw(game, 0, 1, Some(false));
    assert!(!unlit.meshes.is_empty());
    assert!(unlit.meshes.iter().all(|m| m.lamps.is_empty()));

    let lit = draw(game, 1, 2, Some(true));
    let hull = lit.meshes.iter().find(|m| m.key == [-1, 0, 0]).unwrap();
    assert_eq!(hull.lamps.len(), 1);
    let lamp = hull.lamps[0];
    assert_eq!(lamp.at, [15.5, 1.5, 0.5]);
    assert_eq!(lamp.color, [0xff, 0xc0, 0x70]);
    assert_eq!(lamp.level, 14);
    assert_eq!(lamp.side, [0; 3]);

    for step in 2..=6 {
        let moved = draw(game, step, 2, None);
        assert!(moved.meshes.is_empty() && moved.removed.is_empty());
        if step == 6 {
            assert_ne!(moved.place.at, lit.place.at);
            assert_ne!(moved.place.turn, lit.place.turn);
        }
    }

    let off = draw(game, 7, 3, Some(false));
    let bare = off.meshes.iter().find(|m| m.key == hull.key).unwrap();
    assert!(bare.revision > hull.revision);
    assert!(bare.lamps.is_empty());
}
