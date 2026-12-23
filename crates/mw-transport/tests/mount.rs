use glam::Vec3;
use mw_physics::{MaterialId, PhysicsRegistry};
use mw_player::testing::GridView;
use mw_player::{CellVec, Medium, VoxelView};
use mw_transport::{Mount, MountDrive, MountParams};

const FORWARD: MountDrive = MountDrive {
    throttle: 1.0,
    turn: 0.0,
    jump: false,
};

fn run<V: VoxelView>(m: &mut Mount, v: &V, d: MountDrive, secs: f32) {
    let (p, physics) = (MountParams::default(), PhysicsRegistry::with_defaults());
    for _ in 0..(secs * 60.0) as u32 {
        m.step(v, &p, &physics, d, 1.0 / 60.0);
    }
}

#[test]
fn climbs_one_block_but_stops_at_a_two_block_wall() {
    let mut v = GridView::flat();
    for x in -2..=2 {
        for z in -6..=-4 {
            v.block(x, 0, z);
        }
        for y in 0..=2 {
            v.block(x, y, -12);
        }
    }
    let mut m = Mount::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
    run(&mut m, &v, FORWARD, 0.7);
    assert!(m.pos.z < -3.0 && m.pos.y > 0.9, "{:?}", m.pos);
    run(&mut m, &v, FORWARD, 4.0);
    assert!(m.pos.z > -11.0 && m.pos.z < -10.4, "{:?}", m.pos);
    assert!(m.pos.y.abs() < 0.05, "{:?}", m.pos);
}

#[test]
fn a_jump_peaks_near_the_same_height_under_the_shared_gravity() {
    let v = GridView::flat();
    let mut m = Mount::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
    run(&mut m, &v, MountDrive::default(), 0.1);
    let jump = MountDrive {
        jump: true,
        ..Default::default()
    };
    let (p, physics) = (MountParams::default(), PhysicsRegistry::with_defaults());
    assert_eq!(p.gravity, mw_transport::GRAVITY);
    let mut peak = 0.0f32;
    m.step(&v, &p, &physics, jump, 1.0 / 60.0);
    for _ in 0..60 {
        m.step(&v, &p, &physics, MountDrive::default(), 1.0 / 60.0);
        peak = peak.max(m.pos.y as f32);
    }
    // 7.6²/(2·20) ≈ 1.44，离散步进少半步。
    assert!((1.3..1.45).contains(&peak), "{peak}");
}

#[test]
fn jumps_only_from_the_ground() {
    let v = GridView::flat();
    let mut m = Mount::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
    run(&mut m, &v, MountDrive::default(), 0.1);
    let jump = MountDrive {
        jump: true,
        ..Default::default()
    };
    run(&mut m, &v, jump, 0.2);
    assert!(m.pos.y > 1.0, "{:?}", m.pos);
    run(&mut m, &v, MountDrive::default(), 2.0);
    assert!(m.grounded && m.pos.y.abs() < 0.05);
}

/// 平地，全部铺同一种材质。
struct Floor(GridView, &'static str);

impl VoxelView for Floor {
    fn medium(&self, c: CellVec) -> Medium {
        self.0.medium(c)
    }

    fn material(&self, _: CellVec) -> MaterialId {
        MaterialId(self.1.to_owned())
    }
}

/// 在这种地面上跑起来的坐骑。
fn galloping(ground: &'static str) -> (Floor, Mount) {
    let v = Floor(GridView::flat(), ground);
    let mut m = Mount::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
    run(&mut m, &v, FORWARD, 3.0);
    assert!((m.vel.z + 7.5).abs() < 0.01, "{:?}", m.vel);
    (v, m)
}

#[test]
fn stopping_distance_follows_the_friction_of_the_ground() {
    let stop = |ground| {
        let (v, mut m) = galloping(ground);
        let from = m.pos.z;
        run(&mut m, &v, MountDrive::default(), 4.0);
        assert_eq!(m.vel, Vec3::ZERO);
        from - m.pos.z
    };
    // v²/(2μg)，v = 7.5：石头 μ = √(0.75·1.2) = 0.949，冰 μ = √(0.09·1.2) = 0.329。
    let (stone, ice) = (stop("base:plain"), stop("base:ice"));
    assert!((stone - 1.48).abs() < 0.1, "{stone}");
    assert!((ice - 4.28).abs() < 0.1, "{ice}");
}

#[test]
fn ice_makes_a_turning_mount_skid() {
    let aside = |ground| {
        let (v, mut m) = galloping(ground);
        // 当场转向正东，蹄子要先把往北的速度磨掉。
        m.yaw = std::f32::consts::FRAC_PI_2;
        run(&mut m, &v, FORWARD, 0.6);
        m.vel
    };
    let (stone, ice) = (aside("base:plain"), aside("base:ice"));
    assert!(stone.x > 7.0 && stone.z.abs() < 0.5, "{stone:?}");
    assert!(ice.z < -3.0, "冰上还在往原来的方向滑：{ice:?}");
}

#[test]
fn a_leap_cannot_be_steered_and_lands_where_it_was_aimed() {
    let (v, mut m) = galloping("base:plain");
    let (from, p) = (m.pos, MountParams::default());
    let leap = MountDrive {
        jump: true,
        ..FORWARD
    };
    m.step(&v, &p, &PhysicsRegistry::with_defaults(), leap, 1.0 / 60.0);
    assert!(!m.grounded);
    // 空中掉头往回蹬半秒，最多慢下 2·0.5 = 1 格/秒。
    m.yaw = std::f32::consts::PI;
    run(&mut m, &v, FORWARD, 0.5);
    assert!(!m.grounded);
    assert!((m.vel.z + 6.5).abs() < 0.05, "{:?}", m.vel);
    assert!(from.z - m.pos.z > 3.4);
}

#[test]
fn frame_split_does_not_matter() {
    let (v, p) = (Floor(GridView::flat(), "base:ice"), MountParams::default());
    let physics = PhysicsRegistry::with_defaults();
    let mut a = Mount::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
    let mut b = a;
    let drive = MountDrive {
        turn: 0.3,
        ..FORWARD
    };
    for _ in 0..40 {
        a.step(&v, &p, &physics, drive, 1.0 / 20.0);
    }
    for _ in 0..120 {
        b.step(&v, &p, &physics, drive, 1.0 / 60.0);
    }
    assert!(a.pos.distance(b.pos) < 0.05, "{:?} {:?}", a.pos, b.pos);
}
