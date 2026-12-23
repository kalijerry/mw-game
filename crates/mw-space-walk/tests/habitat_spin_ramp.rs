//! #2483 旋转居住舱里走着的人：正转、急/平滑变速、停转惯性、反转，以及与地面间速度可逆。
use glam::{DVec3, Vec3};
use mw_motion::{Drive, Quat, Seat, Time};
use mw_player::testing::GridView;
use mw_player::{cell_at, Carried, MoveInput, Player, PlayerConfig};
use mw_ring::RingShape;
use mw_space::Hold;
use mw_space_store::{SpaceKey, Spaces, Wrap};
use mw_space_walk::{Nearby, Rider, Ring};
use mw_world::{coord, BlockDef, BlockId, BlockPos, Registry};
use std::f64::consts::TAU;

const DT: f32 = 1.0 / 60.0;

/// 客户端试验舱的摆法：真空环、草面，一段石头跑道、一段冰面和一根落点标记柱。
struct Cabin {
    reg: Registry,
    spaces: Spaces,
    key: SpaceKey,
    stone: BlockId,
    ring: Ring,
    rider: Rider,
    player: Player,
    frame: i64,
}

/// 此刻的受力读数。
#[derive(Debug)]
struct Readout {
    in_volume: bool,
    feet_touching: bool,
    constrained: bool,
    load: f64,
    spin: f64,
    surface: BlockId,
}

impl Cabin {
    fn new() -> Self {
        let mut reg = Registry::new();
        let [grass, stone, ice] = ["base:grass", "base:stone", "base:ice"]
            .map(|n| reg.register(BlockDef::solid(n, 0)).unwrap());
        let shape = RingShape::standard();
        let mut spaces = Spaces::new();
        let key = spaces.create(Wrap::new(shape.along(), shape.around()));
        let space = spaces.get_mut(key).unwrap();
        let at = |u: i32, h: i32, s: i32| BlockPos::new(coord(u), coord(h), coord(s));
        for u in 0..i32::try_from(shape.along()).unwrap() {
            for s in 0..i32::try_from(shape.around()).unwrap() {
                space.set(at(u, -1, s), grass).unwrap();
                for h in -3..-1 {
                    space.set(at(u, h, s), stone).unwrap();
                }
            }
        }
        for u in 10..26 {
            space.set(at(u, -1, 14), ice).unwrap();
        }
        for u in 0..8 {
            space.set(at(u, -1, 10), stone).unwrap();
        }
        space.set(at(0, 0, 12), stone).unwrap();
        let ring = Ring {
            seat: Seat {
                at: [0.0, 5000.0, 0.0],
                turn: Quat::IDENTITY,
            },
            drive: Drive::steady(0, 0.0, 1.0 / 30.0),
        };
        Self {
            reg,
            spaces,
            key,
            stone,
            ring,
            rider: Rider::default(),
            player: Player::new(Vec3::ZERO, PlayerConfig::default()),
            frame: 0,
        }
    }

    fn now_ms(&self) -> i64 {
        self.frame * 1000 / 60
    }

    fn run(&mut self, frames: u32) {
        let shape = RingShape::standard();
        for _ in 0..frames {
            self.frame += 1;
            let now = Time::from_ms(self.now_ms());
            let (placed, sample) = self.ring.frame_sample_for(shape, now, [0.0; 3]).unwrap();
            let near = Nearby {
                key: self.key,
                space: self.spaces.get(self.key).unwrap(),
                placed,
                hold: Hold::Touch {
                    leave: shape.field_leave(),
                },
                priority: 0,
            };
            let still = MoveInput::default();
            self.rider
                .step_ring_physics(&mut self.player, &near, &sample, &still, &self.reg, DT);
            let land = GridView::flat();
            self.rider
                .update(&mut self.player, &[near], &land, &self.reg, DT);
        }
    }

    /// 送回内甲板入口：共转、清掉路径历史。
    fn walk_to_entrance(&mut self) {
        let shape = RingShape::standard();
        let now = Time::from_ms(self.now_ms());
        let placed = self.ring.placed_for(shape, now).unwrap();
        let pos = DVec3::new(0.5, 0.0, 10.5);
        let look = self.player.look;
        self.player.carry(Carried {
            pos,
            previous: pos,
            vel: Vec3::ZERO,
            look,
        });
        self.player.body.on_ground = false;
        self.player.body.contact = None;
        self.rider = Rider::inside(self.key, placed);
        self.rider.forget_path();
    }

    fn spin_to(&mut self, lap_seconds: f64, over_ms: u32) {
        let rate = if lap_seconds == 0.0 {
            0.0
        } else {
            1.0 / lap_seconds
        };
        self.ring.drive = self.ring.drive.retarget(self.now_ms(), rate, over_ms);
    }

    fn readout(&self) -> Readout {
        let shape = RingShape::standard();
        let now = Time::from_ms(self.now_ms());
        let (_, sample) = self.ring.frame_sample_for(shape, now, [0.0; 3]).unwrap();
        assert_eq!(self.rider.current(), Some(self.key), "应仍在舱里");
        let contact = self.rider.contact();
        let under = cell_at(self.player.body.pos - DVec3::Y * 0.05);
        let space = self.spaces.get(self.key).unwrap();
        Readout {
            in_volume: contact.in_volume,
            feet_touching: contact.feet_touching,
            constrained: contact.constrained,
            load: contact.normal_load_per_mass,
            spin: sample.spin_local[2],
            surface: space.get(BlockPos::new(under.x, under.y, under.z)),
        }
    }
}

#[test]
fn spin_modes_ramp_return_and_ground_round_trip() {
    let mut cabin = Cabin::new();
    cabin.walk_to_entrance();
    cabin.run(30);
    let r_in = RingShape::standard().inner_deck_radius();
    let expected = |lap: f64| (TAU / lap).powi(2) * r_in;
    let (load30, load15) = (expected(30.0), expected(15.0));
    let r30 = cabin.readout();
    assert!(r30.in_volume && r30.feet_touching && !r30.constrained);
    assert!(
        (r30.load - load30).abs() / load30 < 0.03,
        "r30={r30:?}, load30={load30}"
    );
    assert_eq!(r30.surface, cabin.stone);

    // 急加速（0.5 s 内 30s -> 15s，欧拉切向需求远超摩擦上限）会导致真实打滑、载荷低于共转值。
    cabin.spin_to(15.0, 500);
    cabin.run(60);
    let slip = cabin.readout();
    assert!(
        slip.load < load15 * 0.95,
        "急加速应打滑而非瞬移跟上：{slip:?}, load15={load15}"
    );

    // 回到入口共转并平滑变速（15 s 内 30s -> 15s），载荷应从 load30 平滑升至 load15。
    cabin.spin_to(30.0, 100);
    cabin.run(30);
    cabin.walk_to_entrance();
    cabin.run(10);
    cabin.spin_to(15.0, 15_000);
    cabin.run(960);
    let r15 = cabin.readout();
    assert!(
        (r15.load - load15).abs() / load15 < 0.02,
        "r15={r15:?}, load15={load15}"
    );
    assert_eq!(r15.surface, cabin.stone);

    // 停转时急刹会保留滑行惯性；送回入口共转后，静止试件在停转环上载荷为零；反转同样支持。
    cabin.spin_to(0.0, 100);
    cabin.run(30);
    let coast = cabin.readout();
    assert!(coast.load > 0.1, "急刹停转后滑行者应保留惯性：{coast:?}");
    cabin.walk_to_entrance();
    cabin.run(10);
    let r0 = cabin.readout();
    assert!(r0.load < 1e-3, "静止试件在停转环上载荷应为零：{r0:?}");
    cabin.spin_to(-30.0, 100);
    cabin.run(30);
    // 零转速且无预压时不凭空带人起转；共转进入反转环后应获得正向法向载荷。
    cabin.walk_to_entrance();
    cabin.run(30);
    let rev = cabin.readout();
    assert!(rev.spin < -0.15 && rev.load > load30 * 0.9, "{rev:?}");

    // 离开到普通地面再回到站内：切换同一时刻世界速度可逆。
    let plan = Ring {
        seat: Seat {
            at: [0.5, 400.0, 0.5],
            turn: Quat::IDENTITY,
        },
        drive: Drive::steady(0, 0.0, 1.0 / 30.0),
    };
    let placed = plan
        .placed_for(RingShape::standard(), Time::from_ms(0))
        .unwrap();
    let outer = mw_space::Mover {
        at: [10.0, 329.6, 0.0],
        velocity: [4.0, 1.0, -2.0],
    };
    let back = placed.leave(placed.enter(outer));
    for i in 0..3 {
        assert!((back.velocity[i] - outer.velocity[i]).abs() < 1e-6);
    }
}
