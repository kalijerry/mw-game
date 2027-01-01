//! 玩家机动模块接线集成测试：飞行/滑翔/攀爬/巡航状态切换、惯性与重力耦合、
//! 快捷栏操作与拒收、粗细步长确定性及 64 位远坐标 `Coord` 边界。

use glam::{DVec3, Vec2, Vec3};
use mw_coord::{from_i64, Coord};
use mw_player::cruise::{Intent, Shape};
use mw_player::hotbar::SLOTS;
use mw_player::testing::GridView;
use mw_player::{
    ladder_at, step_aero_glide, AeroGlideConfig, Body, CellVec, Cruise, CruiseConfig, Drive,
    FireworkBoost, FrameInput, Hotbar, Medium, MoveInput, Player, PlayerConfig, Posture, VoxelView,
};

const DT: f32 = 1.0 / 60.0;

struct World {
    ladders: Vec<CellVec>,
    wall_x: Option<Coord>,
    down: Vec3,
}
impl World {
    fn open() -> Self {
        Self {
            ladders: Vec::new(),
            wall_x: None,
            down: Vec3::NEG_Y,
        }
    }
    fn ladder(mut self, x: Coord, z: Coord, y0: Coord, y1: Coord) -> Self {
        self.ladders
            .extend((y0..=y1).map(|y| CellVec::new(x, y, z)));
        self
    }
    fn wall_x(mut self, x: Coord) -> Self {
        self.wall_x = Some(x);
        self
    }
}
impl VoxelView for World {
    fn medium(&self, c: CellVec) -> Medium {
        if c.y < 0 || self.wall_x.is_some_and(|x| c.x >= x) {
            Medium::Solid
        } else {
            Medium::Air
        }
    }
    fn climbable(&self, c: CellVec) -> bool {
        self.ladders.contains(&c)
    }
    fn down(&self) -> Vec3 {
        self.down
    }
}

fn pos(off: Coord, y: f64) -> DVec3 {
    DVec3::new(off as f64 + 0.5, y, off as f64 + 0.5)
}

#[test]
fn boost_rejection_and_flight_cancels_glide_with_boost() {
    let cfg = PlayerConfig {
        aero_glide: true,
        ..Default::default()
    };
    let mut b = Body::new(pos(0, 40.0), &cfg);
    let boost = FireworkBoost::from_tier(2, [0.2, 0.8, 1.0]);
    assert!(!b.set_glide_boost(boost) && b.glide_boost.is_none());
    (b.gliding, b.prone, b.vel) = (true, true, Vec3::new(0.0, -1.0, -10.0));
    assert!(b.set_glide_boost(boost) && b.glide_boost.is_some());
    (b.can_fly, b.flying) = (true, true);
    b.step_with_pitch(
        &GridView::flat(),
        &cfg,
        0.0,
        -0.3,
        &MoveInput::default(),
        DT,
    );
    assert!(b.flying && !b.gliding && b.glide_boost.is_none() && b.posture() == Posture::Standing);
}

#[test]
fn gaining_flight_permission_or_touching_ladder_stops_glide() {
    let cfg = PlayerConfig {
        aero_glide: true,
        ..Default::default()
    };
    let (idle, boost) = (
        MoveInput::default(),
        FireworkBoost::from_tier(1, [1.0, 1.0, 0.0]),
    );
    let mut b = Body::new(pos(0, 25.0), &cfg);
    (b.gliding, b.prone, b.can_fly) = (true, true, true);
    assert!(b.set_glide_boost(boost));
    let rep = b.step_with_pitch(&World::open(), &cfg, 0.0, 0.0, &idle, DT);
    assert!(!b.gliding && b.glide_boost.is_none() && rep.glide_toggled == Some(false));
    let world = World::open().ladder(0, 0, 18, 28);
    let mut b = Body::new(pos(0, 22.0), &cfg);
    (b.gliding, b.prone, b.vel) = (true, true, Vec3::new(0.0, -1.0, -4.0));
    assert!(b.set_glide_boost(boost) && ladder_at(&world, &b.aabb(&cfg)));
    let rep = b.step_with_pitch(&world, &cfg, 0.0, 0.0, &idle, DT);
    assert!(!b.gliding && b.glide_boost.is_none() && rep.glide_toggled == Some(false));
}

#[test]
fn noclip_flight_passes_wall_and_ignores_auto_land() {
    let (world, cfg) = (World::open().wall_x(2), PlayerConfig::default());
    let mut b = Body::new(pos(0, 0.2), &cfg);
    (b.can_fly, b.flying, b.noclip) = (true, true, true);
    let mut input = MoveInput::default();
    (input.right, input.sneak) = (1.0, true);
    for _ in 0..60 {
        b.step(&world, &cfg, 0.0, &input, DT);
    }
    assert!(b.flying && !b.on_ground && b.pos.x > 2.5 && b.pos.y < 0.0);
}

#[test]
fn player_cruise_reset_preserves_chosen_and_losing_can_fly_drops() {
    let world = World::open();
    let mut p = Player::new(pos(0, 15.0), PlayerConfig::default());
    (p.body.can_fly, p.body.flying, p.cruise.enabled) = (true, true, true);
    p.cruise.set_speed(Some(40.0));
    let mut fwd = FrameInput::default();
    fwd.movement.forward = 1.0;
    for _ in 0..10 {
        p.update(&world, &fwd, DT);
    }
    assert!(p.cruise.speed() > 30.0);
    p.reset_input_state();
    assert_eq!((p.cruise.speed(), p.cruise.chosen()), (0.0, Some(40.0)));
    p.body.can_fly = false;
    let y0 = p.body.pos.y;
    for _ in 0..20 {
        p.update(&world, &FrameInput::default(), DT);
    }
    assert!(!p.body.flying && p.body.drive == Drive::default() && p.body.pos.y < y0 - 0.5);
}

#[test]
fn climb_respects_gravity_toggle_and_inertia_coupling() {
    let (cfg, idle) = (PlayerConfig::default(), MoveInput::default());
    let mut b = Body::new(pos(0, 5.0), &cfg);
    b.vel = Vec3::new(2.0, -3.0, 0.0);
    assert!(b.ladder_velocity(&cfg, &idle, Vec2::ZERO, false, DT).y > -3.0);
    let mut pull = b.clone();
    for _ in 0..30 {
        pull.vel = pull.ladder_velocity(&cfg, &idle, Vec2::ZERO, true, DT);
    }
    assert!((pull.vel.y + cfg.climb_speed).abs() < 0.05);
    b.note_pushing(true);
    for _ in 0..30 {
        b.vel = b.ladder_velocity(&cfg, &idle, Vec2::ZERO, true, DT);
    }
    assert!((b.vel.y - cfg.climb_speed).abs() < 0.05 && b.vel.x.abs() < 0.05);
    let mut tilted = World::open();
    tilted.down = Vec3::new(0.6, -0.8, 0.0);
    let mut bt = Body::new(pos(0, 20.0), &cfg);
    (bt.can_fly, bt.flying) = (true, true);
    for _ in 0..20 {
        bt.step(&tilted, &cfg, 0.0, &idle, DT);
    }
    assert!(bt.vel.length() < 1e-4);
    bt.can_fly = false;
    for _ in 0..20 {
        bt.step(&tilted, &cfg, 0.0, &idle, DT);
    }
    assert!(bt.vel.x > 0.5 && bt.vel.y < -0.5);
}

#[test]
fn hotbar_operations_reject_out_of_bounds_and_apply_order_in_player() {
    let mut bar = Hotbar::default();
    assert_eq!(bar.selected(), 0);
    bar.select(4);
    bar.select(SLOTS);
    bar.select(usize::MAX);
    assert_eq!(bar.selected(), 4);
    bar.scroll(0);
    bar.scroll(19);
    assert_eq!(bar.selected(), (4 + 19) % SLOTS);
    bar.scroll(-19);
    assert_eq!(bar.selected(), 4);
    let world = World::open();
    let mut p = Player::new(pos(0, 0.0), PlayerConfig::default());
    let mut fi = FrameInput::default();
    (fi.slot_key, fi.scroll) = (Some(7), 2);
    p.update(&world, &fi, DT);
    assert_eq!(p.hotbar.selected(), 0);
    (fi.slot_key, fi.scroll) = (Some(SLOTS + 3), -1);
    p.update(&world, &fi, DT);
    assert_eq!(p.hotbar.selected(), SLOTS - 1);
}

#[test]
fn coarse_and_fine_step_determinism_holds() {
    let world = World::open();
    // 禁用每帧 cruise 规划后，相同游戏时长按单帧/双帧驱动固定时钟结果逐位一致。
    let run = |dt: f32, n: usize| {
        let mut p = Player::new(pos(0, 10.0), PlayerConfig::default());
        (p.body.can_fly, p.body.flying) = (true, true);
        let mut fi = FrameInput::default();
        (fi.slot_key, fi.movement.forward, fi.movement.jump) = (Some(3), 1.0, true);
        for _ in 0..n {
            p.update(&world, &fi, dt);
        }
        (p.body.pos, p.body.vel, p.hotbar.selected())
    };
    assert_eq!(run(1.0 / 30.0, 1), run(DT, 2));
    let aero = AeroGlideConfig::default();
    let sim = |dt: f32, steps: usize| {
        let mut v = Vec3::new(0.0, -1.0, -12.0);
        for k in 0..steps {
            let pitch = if k * 2 < steps { -0.5 } else { 0.35 };
            v = step_aero_glide(v, 0.0, pitch, &aero, None, dt);
        }
        v
    };
    let (vc, vf) = (sim(DT, 60), sim(DT * 0.5, 120));
    assert!(vc.is_finite() && vf.is_finite() && vc.distance(vf) < 1.5);
}

#[test]
fn far_coord_cruise_climb_and_glide_match_origin() {
    let cfg = PlayerConfig {
        aero_glide: true,
        ..Default::default()
    };
    let ccfg = CruiseConfig::default();
    let cruise_at = |off: Coord| {
        let (world, mut c) = (World::open().wall_x(off + 12), Cruise::default());
        (c.enabled, _) = (true, c.set_speed(Some(60.0)));
        let shape = Shape {
            feet: pos(off, 20.0),
            radius: cfg.radius,
            height: cfg.height,
        };
        let intent = Intent {
            wish: Vec3::X,
            look: Vec3::X,
            base: cfg.fly_speed,
            sprint: false,
        };
        (c.plan(&world, &ccfg, shape, intent, DT), c.limit())
    };
    let climb_at = |off: Coord| {
        let (world, start) = (World::open().ladder(off, off, 10, 25), pos(off, 14.0));
        let mut b = Body::new(start, &cfg);
        assert!(ladder_at(&world, &b.aabb(&cfg)));
        let up = MoveInput {
            jump: true,
            ..Default::default()
        };
        for _ in 0..30 {
            b.step(&world, &cfg, 0.0, &up, DT);
        }
        b.pos - start
    };
    let glide_at = |off: Coord| {
        let (world, start) = (World::open(), pos(off, 40.0));
        let mut b = Body::new(start, &cfg);
        (b.gliding, b.prone, b.vel) = (true, true, Vec3::new(0.0, -1.0, -8.0));
        assert!(b.set_glide_boost(FireworkBoost::from_tier(1, [1.0, 0.5, 0.0])));
        for _ in 0..30 {
            b.step_with_pitch(&world, &cfg, 0.0, 0.0, &MoveInput::default(), DT);
        }
        b.pos - start
    };
    let (oc, ol, og) = (cruise_at(0), climb_at(0), glide_at(0));
    let scale = |d| if let Drive::Scale(s) = d { s } else { panic!() };
    let far = [
        (1 << 31) + 4096,
        -(1 << 31) - 4096,
        99_900_000_000,
        -99_900_000_000,
    ];
    for off in far.into_iter().filter_map(from_i64) {
        let (cf, tol) = (
            cruise_at(off),
            1e-3 + (off as f64).abs() * f64::EPSILON * 240.0,
        );
        assert!(
            cf.1 == oc.1 && (scale(cf.0) - scale(oc.0)).abs() < 1e-4,
            "c {off}"
        );
        assert!(
            climb_at(off).distance(ol) < tol && glide_at(off).distance(og) < tol,
            "{off}"
        );
    }
}
