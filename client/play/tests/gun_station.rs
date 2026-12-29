//! 用客户端帧输入操作炮位，验证发往权威端的命令、轨迹和延迟快照的显示。

mod gun_salvo;
mod kit;

use mw_fleet::{BlockUpdate, Heading, VehicleBlocks, VehicleFrame, VehicleView, CORE};
use mw_gun_deck::{GunAction, GunFrame, GunOrder, GunState, Shot, Strike};
use mw_motion::Pose;
use mw_play::{RemoteCmd, VoxelGame};
use mw_player::FrameInput;
use mw_world::{BlockRegistry, Chunk, ChunkPos};

fn scene() -> (VoxelGame, GunFrame) {
    let mut game = kit::blank_remote(&Default::default());
    game.apply_remote_spawn([8.5, 16., 8.5]);
    let stone = game.registry().lookup("base:stone").unwrap();
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(stone));
    game.apply_remote_chunk(ChunkPos::new(0, 1, 0), Chunk::default());
    let mut guns = GunFrame {
        step: 10,
        dim: game.active_dimension().as_str().to_owned(),
        ..Default::default()
    };
    guns.turrets.push(GunState {
        space: 7,
        ring: [0, 1, 0],
        facing: 270_000,
        barrel: 2,
        ..Default::default()
    });
    game.apply_remote_vehicles(&VehicleFrame {
        dim: guns.dim.clone(),
        now_ms: 1000,
        vehicles: vec![VehicleView {
            key: 7,
            revision: 1,
            driver: None,
            core: Some([1, 0, 0]),
            heading: Heading::North,
            levers: [0.; 3],
            pose: Pose {
                at: [8., 16., 5.],
                ..Pose::REST
            },
            telemetry: None,
            blocks: Some(BlockUpdate::whole(
                1,
                VehicleBlocks {
                    names: [
                        CORE,
                        "base:gun_loader",
                        "base:gun_ring_light",
                        "base:gun_barrel",
                        "base:stone",
                    ]
                    .map(String::from)
                    .to_vec(),
                    cells: vec![
                        ([1, 0, 0], 0),
                        ([0, 0, 0], 1),
                        ([0, 1, 0], 2),
                        ([0, 2, 0], 4),
                        ([0, 2, -1], 3),
                        ([0, 2, -2], 3),
                    ],
                },
            )),
        }],
        ..Default::default()
    });
    game.apply_guns(guns.clone());
    (game, guns)
}

fn click() -> FrameInput {
    FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    }
}

fn action(game: &mut VoxelGame) -> GunAction {
    let cmds = game.remote_use_cmds();
    let [RemoteCmd::Gun(GunOrder {
        space: 7,
        ring: [0, 1, 0],
        action,
    })] = &cmds[..]
    else {
        panic!("炮位按键不应同时挖放、开窗或攻击：{cmds:?}")
    };
    *action
}

#[test]
fn ring_captures_mouse_until_sneaking_and_only_fires_once_per_press() {
    let (mut g, mut frame) = scene();
    g.frame(&click(), 0.05);
    let preview = g.vehicle_pieces(1);
    assert!(!preview.is_empty());
    assert!(preview.iter().all(|m| m.opaque.is_valid()));
    let turn = FrameInput {
        mouse_delta: glam::Vec2::new(100., -20.),
        ..Default::default()
    };
    let out = g.frame(&turn, 0.05);
    assert!(out.notices.iter().any(|n| n.contains("已进入炮位")));
    for _ in 0..4 {
        g.frame(&FrameInput::default(), 0.05);
    }
    let GunAction::Aim { yaw, pitch } = action(&mut g) else {
        panic!("鼠标转动没有瞄准")
    };
    assert!(yaw > 0 && pitch > 0);
    g.frame(
        &FrameInput {
            slot_key: Some(1),
            ..click()
        },
        0.05,
    );
    assert_eq!(action(&mut g), GunAction::Load { he: true });
    frame.step += 1;
    frame.turrets[0].breech = 2;
    frame.turrets[0].left = 200;
    g.apply_guns(frame.clone());
    g.frame(&click(), 0.05);
    assert_eq!(action(&mut g), GunAction::Unload);
    frame.step += 200;
    frame.turrets[0].left = 0;
    g.apply_guns(frame);
    let fire = FrameInput {
        attack_held: true,
        ..Default::default()
    };
    for _ in 0..4 {
        g.frame(&fire, 0.05);
    }
    assert_eq!(action(&mut g), GunAction::Fire);
    let mut leave = FrameInput::default();
    leave.movement.sneak = true;
    g.frame(&leave, 0.05);
    assert!(g.vehicle_pieces(2).is_empty());
}

#[test]
fn late_shot_is_discarded_and_splash_then_hit_appear_once() {
    let (mut g, mut frame) = scene();
    g.frame(&click(), 0.05);
    let mut earlier = frame.clone();
    earlier.shells.push(Shot {
        at: [24., 17., 1.],
        velocity: [80., 0., 0.],
        id: 3,
        heavy: false,
    });
    g.apply_guns(earlier.clone());
    assert!(g.vehicle_pieces(1).iter().any(|m| m.key[0] == 1));
    frame.step = 18;
    frame.events = [0, 2]
        .map(|kind| Strike {
            id: 3,
            step: 18,
            at: [45., 16., 1.],
            kind,
            space: if kind == 2 { 8 } else { 0 },
        })
        .to_vec();
    g.apply_guns(frame.clone());
    g.apply_guns(earlier);
    g.apply_guns(frame);
    let out = g.frame(&FrameInput::default(), 0.05);
    let ear = [45., 16., 1.];
    let heard: Vec<_> = g.take_naval_sounds(ear).map(|s| s.0).collect();
    assert_eq!(heard, ["base:naval_splash", "base:naval_impact"]);
    assert_eq!(g.take_naval_sounds(ear).count(), 0);
    g.frame(&FrameInput::default(), 0.05);
    assert_eq!(g.take_naval_sounds(ear).count(), 0);
    for text in ["炮弹落水", "命中船体"] {
        assert_eq!(out.notices.iter().filter(|n| n.contains(text)).count(), 1);
    }
    // 远处听不到水花；下一次近距离落点按距离衰减，暂停时尚不发声。
    let mut next = GunFrame {
        step: 19,
        dim: g.active_dimension().as_str().to_owned(),
        ..Default::default()
    };
    next.events.push(Strike {
        id: 4,
        step: 19,
        at: ear,
        ..Strike::default()
    });
    g.apply_guns(next.clone());
    g.frame(&FrameInput::default(), 0.05);
    assert_eq!(g.take_naval_sounds([500.; 3]).count(), 0);
    next.events[0].id += 1;
    g.apply_guns(next);
    g.frame(&FrameInput::default(), 0.);
    assert_eq!(g.take_naval_sounds(ear).count(), 0);
    g.frame(&FrameInput::default(), 0.05);
    let half = g.take_naval_sounds([113., 16., 1.]).next().unwrap();
    assert_eq!(half, ("base:naval_splash", ear, 0.5));
    let meshes = g.vehicle_pieces(2);
    assert!(!meshes.iter().any(|m| m.key[0] == 1));
    assert!(meshes.iter().any(|m| m.key[0] == 2));
    g.reset_remote_life();
    assert!(g.vehicle_pieces(3).is_empty());
}
