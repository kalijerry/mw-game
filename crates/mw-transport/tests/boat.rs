//! 小船的受力：期望值都由 `g = 20` 和 [`BoatParams`] 里的系数手算，不取自运行结果。

use glam::{Vec2, Vec3};
use mw_coord::coord;
use mw_physics::{MaterialId, PhysicsRegistry};
use mw_player::testing::GridView;
use mw_player::{CellVec, Medium, VoxelView};
use mw_transport::{Boat, BoatDrive, BoatParams};

const FORWARD: BoatDrive = BoatDrive {
    throttle: 1.0,
    turn: 0.0,
};
const REST: BoatDrive = BoatDrive {
    throttle: 0.0,
    turn: 0.0,
};

/// 带水流和地面材质的小世界。
struct Scene {
    grid: GridView,
    flow: Vec2,
    ground: &'static str,
}

impl VoxelView for Scene {
    fn medium(&self, c: CellVec) -> Medium {
        self.grid.medium(c)
    }
    fn current(&self, _: CellVec) -> Vec2 {
        self.flow
    }
    fn material(&self, _: CellVec) -> MaterialId {
        MaterialId(self.ground.to_owned())
    }
    fn break_seconds(&self, c: CellVec) -> Option<f32> {
        self.grid.break_seconds(c)
    }
    fn usable(&self, c: CellVec) -> bool {
        self.grid.usable(c)
    }
}

fn land(ground: &'static str) -> Scene {
    Scene {
        grid: GridView::flat(),
        flow: Vec2::ZERO,
        ground,
    }
}

/// `depth` 格深的水，水面在 y = 1。
fn lake(depth: i32) -> Scene {
    let mut s = land("base:plain");
    s.grid.floor_y = coord(1 - depth);
    s.grid.water_box(
        CellVec::new(-40, coord(1 - depth), -40),
        CellVec::new(40, 0, 40),
    );
    s
}

fn run(b: &mut Boat, v: &Scene, d: BoatDrive, secs: f32) {
    let (p, physics) = (BoatParams::default(), PhysicsRegistry::with_defaults());
    for _ in 0..(secs * 60.0).round() as u32 {
        b.step(v, &p, &physics, d, 1.0 / 60.0);
    }
}

#[test]
fn an_airborne_boat_falls_freely_and_keeps_its_way() {
    let v = land("base:plain");
    let mut b = Boat::new(Vec3::new(0.5, 20.0, 0.5), 0.0);
    b.vel = Vec3::new(3.0, 0.0, 0.0);
    run(&mut b, &v, FORWARD, 0.5);
    // ½·20·0.5² = 2.5 格，速度 10。空中划桨不起作用。
    assert!((b.pos.y - 17.5).abs() < 1e-3, "{:?}", b.pos);
    assert!((b.vel - Vec3::new(3.0, -10.0, 0.0)).length() < 1e-3);
}

#[test]
fn a_dropped_boat_plunges_bobs_up_and_rests_at_its_draft() {
    let v = lake(4);
    let want = f64::from(1.0 - BoatParams::default().draft);
    let mut b = Boat::new(Vec3::new(0.5, 4.0, 0.5), 0.0);
    let mut low = f64::MAX;
    for _ in 0..60 {
        run(&mut b, &v, REST, 0.05);
        low = low.min(b.pos.y);
    }
    assert!(low < want - 0.2, "落水后要先沉下去：{low}");
    assert!(low > -1.0, "没有一路沉到底：{low}");
    assert!((b.pos.y - want).abs() < 0.01, "{}", b.pos.y);
}

#[test]
fn thrust_and_drag_balance_at_the_rated_speed_both_ways() {
    let (v, p) = (lake(1), BoatParams::default());
    let back = BoatDrive {
        throttle: -1.0,
        turn: 0.0,
    };
    for (drive, want) in [(FORWARD, p.water_speed), (back, -p.reverse_speed)] {
        let mut b = Boat::new(Vec3::new(0.5, 0.75, 0.5), 0.0);
        run(&mut b, &v, drive, 4.5);
        assert!(
            (b.speed() - want).abs() < want.abs() * 0.05,
            "{}",
            b.speed()
        );
        assert!((b.pos.x - 0.5).abs() < 1e-3);
    }
}

#[test]
fn a_coasting_boat_glides_as_far_as_its_drag_allows() {
    let v = lake(1);
    let mut b = Boat::new(Vec3::new(0.5, 0.75, 30.0), 0.0);
    b.vel.z = -8.0;
    run(&mut b, &v, REST, 20.0);
    // 阻力 0.35v + 0.05v²，滑行 ln(1 + 0.05·8/0.35) / 0.05 = 15.24 格。
    let went = 30.0 - b.pos.z;
    assert!((went - 15.24).abs() < 0.3, "{went}");
}

#[test]
fn a_turning_boat_skids_a_little_then_follows_its_bow() {
    let v = lake(1);
    let mut b = Boat::new(Vec3::new(0.5, 0.75, 0.5), std::f32::consts::FRAC_PI_2);
    b.vel.z = -6.0;
    run(&mut b, &v, REST, 0.1);
    assert!(b.vel.z < -4.0, "横漂不会当场消失：{}", b.vel.z);
    run(&mut b, &v, REST, 1.4);
    assert!(b.vel.z.abs() < 0.1, "龙骨很快压住横漂：{}", b.vel.z);
}

#[test]
fn a_current_carries_an_idle_boat() {
    let mut v = lake(1);
    v.flow = Vec2::new(1.5, 0.0);
    let mut b = Boat::new(Vec3::new(0.5, 0.75, 0.5), 0.0);
    run(&mut b, &v, REST, 4.0);
    assert!((b.vel.x - 1.5).abs() < 0.02, "{}", b.vel.x);
}

#[test]
fn ice_lets_a_beached_boat_slide_much_further_than_stone() {
    let slide = |ground| {
        let mut b = Boat::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
        let v = land(ground);
        run(&mut b, &v, REST, 0.1);
        b.vel.z = -6.0;
        run(&mut b, &v, REST, 6.0);
        assert_eq!(b.vel, Vec3::ZERO);
        0.5 - b.pos.z
    };
    // v² / (2μg)：石头 μ = √(0.75·0.5) = 0.612，冰 μ = √(0.09·0.5) = 0.212。
    let (stone, ice) = (slide("base:plain"), slide("base:ice"));
    assert!((stone - 1.47).abs() < 0.1, "{stone}");
    assert!((ice - 4.24).abs() < 0.1, "{ice}");
}

#[test]
fn a_wall_stops_the_hull_without_overlap() {
    let mut v = lake(1);
    for x in -3..=3 {
        v.grid.block(x, 0, -5);
        v.grid.block(x, 1, -5);
    }
    let mut b = Boat::new(Vec3::new(0.5, 0.75, 3.0), 0.0);
    run(&mut b, &v, FORWARD, 4.0);
    assert!(b.pos.z as f32 - BoatParams::default().half_width >= -4.0 - 1e-3);
    assert!(b.speed() < 0.2);
}

#[test]
fn poling_on_land_is_slow_and_frame_split_does_not_matter() {
    let mut b = Boat::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
    run(&mut b, &land("base:plain"), FORWARD, 3.0);
    assert!((b.speed() - BoatParams::default().land_speed).abs() < 0.01);

    let (v, p) = (lake(1), BoatParams::default());
    let physics = PhysicsRegistry::with_defaults();
    let mut a = Boat::new(Vec3::new(0.5, 0.75, 20.0), 0.0);
    let mut c = a;
    for _ in 0..40 {
        a.step(&v, &p, &physics, FORWARD, 1.0 / 20.0);
    }
    for _ in 0..120 {
        c.step(&v, &p, &physics, FORWARD, 1.0 / 60.0);
    }
    assert!(a.pos.distance(c.pos) < 0.05, "{:?} {:?}", a.pos, c.pos);
}

#[test]
fn ice_pack_ice_and_blue_ice_enable_high_speed_highways_and_longer_coasting() {
    let p = BoatParams::default();
    let drive_speed = |ground| {
        let mut b = Boat::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
        let v = land(ground);
        run(&mut b, &v, REST, 0.1);
        run(&mut b, &v, FORWARD, 8.0);
        b.speed()
    };
    let (v_ice, v_pack, v_blue) = (
        drive_speed("base:ice"),
        drive_speed("base:pack_ice"),
        drive_speed("base:blue_ice"),
    );
    assert!((v_ice - p.ice_speed).abs() < 0.5, "ice={v_ice}");
    assert!((v_pack - p.pack_ice_speed).abs() < 0.5, "pack={v_pack}");
    assert!((v_blue - p.blue_ice_speed).abs() < 1.0, "blue={v_blue}");

    let coast = |ground| {
        let mut b = Boat::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
        let v = land(ground);
        run(&mut b, &v, REST, 0.1);
        b.vel.z = -6.0;
        run(&mut b, &v, REST, 15.0);
        0.5 - b.pos.z
    };
    let (d_ice, d_pack, d_blue) = (
        coast("base:ice"),
        coast("base:pack_ice"),
        coast("base:blue_ice"),
    );
    assert!(
        d_ice < d_pack && d_pack < d_blue,
        "{d_ice} {d_pack} {d_blue}"
    );

    // 蓝冰高速撞墙不穿模且不报错。
    let mut wall = land("base:blue_ice");
    for x in -3..=3 {
        wall.grid.block(x, 0, -40);
        wall.grid.block(x, 1, -40);
    }
    let mut fast = Boat::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
    run(&mut fast, &wall, REST, 0.1);
    run(&mut fast, &wall, FORWARD, 5.0);
    assert!(fast.pos.z as f32 - p.half_width >= -39.0 - 1e-3);
}
