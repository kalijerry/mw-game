//! #2668 飞掠大环外壁和穿过环孔：位置、速度、视角都与没有大环时一样。
use glam::Vec3;
use mw_motion::{Drive, Quat, Seat, Time};
use mw_player::testing::GridView;
use mw_player::{FrameInput, Player, PlayerConfig};
use mw_ring::RingShape;
use mw_space::Hold;
use mw_space_store::{Space, SpaceKey, Spaces, Wrap};
use mw_space_walk::{Nearby, Rider, Ring};
use mw_world::{coord, BlockDef, BlockPos, Registry};

const DT: f32 = 1.0 / 60.0;

fn floored(shape: RingShape) -> (Registry, Spaces, SpaceKey) {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 0)).unwrap();
    let mut spaces = Spaces::new();
    let key = spaces.create(Wrap::new(shape.along(), shape.around()));
    let space = spaces.get_mut(key).unwrap();
    for u in 0..i32::try_from(shape.along()).unwrap() {
        for s in 0..i32::try_from(shape.around()).unwrap() {
            let at = BlockPos::new(coord(u), coord(-1), coord(s));
            space.set(at, stone).unwrap();
        }
    }
    (reg, spaces, key)
}

/// 飞一秒。`ring` 为大环的每秒圈数、编号和方块。
fn fly_past(
    ring: Option<(f64, SpaceKey, &Space)>,
    reg: &Registry,
    start: Vec3,
    vel: Vec3,
) -> (Vec3, Vec3, f32, f32) {
    let shape = RingShape::standard();
    let center_y = shape.radius() + shape.rim() + 39.0;
    let land = GridView::flat();
    let mut player = Player::new(start, PlayerConfig::default());
    player.body.can_fly = true;
    player.body.flying = true;
    player.look.yaw = 0.4;
    player.look.pitch = -0.15;
    player.teleport(start);
    player.body.vel = vel;
    let mut rider = Rider::default();
    for frame in 1..=60 {
        player.update(&land, &FrameInput::default(), DT);
        if let Some((rate, key, space)) = ring {
            let ring = Ring {
                seat: Seat {
                    at: [0.0, center_y, -130.0],
                    turn: Quat::IDENTITY,
                },
                drive: Drive::steady(0, 0.0, rate),
            };
            let now = Time::from_ms(frame * 1000 / 60);
            let near = Nearby {
                key,
                space,
                placed: ring.placed_for(shape, now).unwrap(),
                // 客户端对飞行中的人就是这样给的。
                hold: Hold::Never,
                priority: 0,
            };
            rider.update(&mut player, &[near], &land, reg, DT);
            assert!(
                rider.current().is_none(),
                "飞行经过大环不得被吸入局部坐标系"
            );
            let contact = rider.contact();
            assert!(!contact.in_volume && !contact.feet_touching);
            assert_eq!(contact.normal_load_per_mass, 0.0);
        }
    }
    (
        player.body.pos.as_vec3(),
        player.body.vel,
        player.look.yaw,
        player.look.pitch,
    )
}

#[test]
fn flying_outside_and_through_ring_matches_no_ring_baseline() {
    let shape = RingShape::standard();
    let (reg, spaces, key) = floored(shape);
    let r_out = (shape.radius() + shape.rim()) as f32;
    let r_in = shape.inner_deck_radius() as f32;
    let center = Vec3::new(0.0, r_out + 39.0, -130.0);
    // 外壁 8 格悬停、沿轴心穿越、偏心穿越（离内甲板 8 格）。
    for (offset, vel) in [
        (Vec3::new(r_out + 8.0, 0.0, 0.0), Vec3::ZERO),
        (Vec3::new(0.0, 0.0, -30.0), Vec3::new(0.0, 0.0, 10.0)),
        (Vec3::new(r_in - 8.0, 0.0, -30.0), Vec3::new(0.0, 0.0, 10.0)),
    ] {
        let base = fly_past(None, &reg, center + offset, vel);
        for rate in [0.0, 1.0 / 30.0, -1.0 / 30.0] {
            let ring = Some((rate, key, spaces.get(key).unwrap()));
            let got = fly_past(ring, &reg, center + offset, vel);
            assert!(
                (got.0 - base.0).length() < 1e-4,
                "offset={offset}, rate={rate}: {got:?} vs {base:?}"
            );
            assert!(
                (got.1 - base.1).length() < 1e-4,
                "vel mismatch: {got:?} vs {base:?}"
            );
            assert!(
                (got.2 - base.2).abs() < 1e-5,
                "yaw forced: {got:?} vs {base:?}"
            );
            assert!(
                (got.3 - base.3).abs() < 1e-5,
                "pitch forced: {got:?} vs {base:?}"
            );
        }
    }
}
