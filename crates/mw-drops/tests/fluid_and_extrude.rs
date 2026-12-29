//! 掉落物方块嵌入挤出（含 `+Y` 优先、唤醒与 ±999 亿大坐标）与真实液面浮力/流向漂移验收测试。

use mw_coord::Coord;
use mw_drops::{DropEnv, Drops, Field, FrameSample, FLAG_IN_FLUID, FLAG_SLEEPING, RADIUS};
use mw_physics::FIXED_DT;
use std::collections::BTreeSet;

const R: f64 = RADIUS as f64;
const DT: f32 = FIXED_DT as f32;
const SOURCE_H: f64 = 0.875;

fn stack_64(_: u32) -> u32 {
    64
}

struct Solids {
    cells: BTreeSet<[Coord; 3]>,
    floor_y: Option<Coord>,
}

impl Solids {
    fn new(floor_y: Option<Coord>) -> Self {
        Self {
            cells: BTreeSet::new(),
            floor_y,
        }
    }

    fn add(&mut self, cell: [Coord; 3]) {
        self.cells.insert(cell);
    }
}

impl Field for Solids {
    fn solid(&self, c: [Coord; 3]) -> bool {
        self.floor_y.is_some_and(|fy| c[1] < fy) || self.cells.contains(&c)
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

struct WaterPool {
    floor_y: Coord,
    top_y: Coord,
    flow: [f32; 2],
    surface_offset: f64,
}

impl Field for WaterPool {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[1] < self.floor_y
    }
    fn wet(&self, c: [Coord; 3]) -> bool {
        c[1] >= self.floor_y && c[1] <= self.top_y
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        self.flow
    }
    fn fluid_surface_y(&self, c: [Coord; 3]) -> Option<f64> {
        if !self.wet(c) {
            return None;
        }
        let h = if c[1] < self.top_y {
            1.0
        } else {
            self.surface_offset
        };
        Some(c[1] as f64 + h)
    }
}

#[test]
fn embedded_drop_prefers_upward_extrusion_and_wakes_sleeping_stack() {
    let mut world = Solids::new(Some(0));
    let mut drops = Drops::new();
    let id = drops.spawn([0.5, R, 0.5], [0.0; 3], 1, 1, 0.0).unwrap();
    for _ in 0..18 {
        drops.tick(DT, &world, &stack_64);
    }
    assert_ne!(drops.motion_state(id).flags & FLAG_SLEEPING, 0);

    // 在休眠掉落物所在格放置实心块，即使偏近 +X 格面且四周皆空，也必须优先向 +Y 挤出并唤醒。
    world.add([0, 0, 0]);
    drops.tick(DT, &world, &stack_64);
    let popped = drops.get(id).unwrap();
    assert!(popped.pos[1] > 1.0 + R, "pos={:?}", popped.pos);
    assert!(popped.vel[1] > 0.0, "vel={:?}", popped.vel);
    assert_eq!(drops.motion_state(id).flags & FLAG_SLEEPING, 0);

    // 自由落回后稳定停在新方块顶面。
    for _ in 0..120 {
        drops.tick(DT, &world, &stack_64);
    }
    let settled = drops.get(id).unwrap();
    assert!(
        (settled.pos[1] - (1.0 + R)).abs() < 1e-3,
        "y={}",
        settled.pos[1]
    );
}

#[test]
fn six_neighbor_extrusion_picks_nearest_horizontal_then_down_and_keeps_trapped() {
    // 顶部封住时选水平最近邻格（偏近 -X）。
    let mut w = Solids::new(None);
    w.add([0, 0, 0]);
    w.add([0, 1, 0]);
    let mut d = Drops::new();
    let id = d.spawn([0.2, 0.5, 0.5], [0.0; 3], 1, 1, 0.0).unwrap();
    d.tick(DT, &w, &stack_64);
    assert!(
        d.get(id).unwrap().pos[0] < -R,
        "pos={:?}",
        d.get(id).unwrap().pos
    );

    // 上方与四周全封时才退回到 -Y。
    for dir in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        w.add(dir);
    }
    let mut down = Drops::new();
    let did = down.spawn([0.5, 0.5, 0.5], [0.0; 3], 1, 1, 0.0).unwrap();
    down.tick(DT, &w, &stack_64);
    assert!(
        down.get(did).unwrap().pos[1] < -R,
        "pos={:?}",
        down.get(did).unwrap().pos
    );

    // 六面全封时不瞬移进实心格。
    w.add([0, -1, 0]);
    let mut boxed = Drops::new();
    let bid = boxed.spawn([0.5, 0.5, 0.5], [0.0; 3], 1, 1, 0.0).unwrap();
    boxed.tick(DT, &w, &stack_64);
    assert_eq!(boxed.get(bid).unwrap().pos, [0.5, 0.5, 0.5]);
}

#[test]
fn neighbor_clip_nudges_back_inside_open_cell() {
    let mut w = Solids::new(Some(0));
    w.add([1, 0, 0]);
    let mut d = Drops::new();
    let id = d.spawn([0.95, 0.5, 0.5], [0.0; 3], 1, 1, 0.0).unwrap();
    d.tick(DT, &w, &stack_64);
    let p = d.get(id).unwrap();
    assert!(p.pos[0] <= 1.0 - R, "应退回空气格 x=0，实际 {:?}", p.pos);
    assert!(p.pos[1] < 1.0, "不应被抬高到墙顶，实际 {:?}", p.pos);
}

#[test]
fn far_coord_extrusion_matches_origin_and_never_false_triggers() {
    let far = if size_of::<Coord>() > 4 {
        99_900_000_000
    } else {
        2_000_000_000
    };
    for at in [0_i64, far, -far] {
        let base = at as f64;
        let cx = Coord::try_from(at).unwrap();
        let mut w = Solids::new(Some(0));
        let mut d = Drops::new();
        let resting = d
            .spawn([base + 0.5, R, 0.5 - base], [0.0; 3], 1, 1, 0.0)
            .unwrap();
        d.tick(DT, &w, &stack_64);
        assert_eq!(d.get(resting).unwrap().pos[1], R, "at={at}");

        w.add([cx, 0, -cx]);
        d.tick(DT, &w, &stack_64);
        let p = d.get(resting).unwrap();
        assert!(p.pos[1] > 1.0 + R, "at={at}: {:?}", p.pos);
        assert!((p.pos[0] - (base + 0.5)).abs() < 1e-3, "at={at}");
    }
}

#[test]
fn still_water_settles_at_real_surface_height_without_jitter() {
    let pool = WaterPool {
        floor_y: 0,
        top_y: 0,
        flow: [0.0, 0.0],
        surface_offset: SOURCE_H,
    };
    // 从水底上浮与从上方坠入都应稳定停在 0.875 附近，不反复穿越 y = 1.0。
    for start_y in [0.2, 1.4] {
        let mut d = Drops::new();
        let id = d.spawn([0.5, start_y, 0.5], [0.0; 3], 1, 1, 0.0).unwrap();
        let mut crossings = 0u32;
        let mut was_above = start_y >= 1.0;
        for _ in 0..360 {
            d.tick(DT, &pool, &stack_64);
            let above = d.get(id).unwrap().pos[1] >= 1.0;
            if above != was_above {
                crossings += 1;
                was_above = above;
            }
        }
        let it = d.get(id).unwrap();
        assert!((it.pos[1] - SOURCE_H).abs() < 0.03, "y={}", it.pos[1]);
        assert!(it.vel[1].abs() < 0.05, "vy={}", it.vel[1]);
        assert_ne!(d.motion_state(id).flags & FLAG_IN_FLUID, 0);
        assert!(crossings <= 1, "crossings={crossings}");
    }
}

#[test]
fn flowing_water_drifts_horizontally_and_clears_fluid_flag_on_exit() {
    let stream = WaterPool {
        floor_y: 0,
        top_y: 0,
        flow: [0.8, -0.4],
        surface_offset: 5.0 * SOURCE_H / 8.0,
    };
    let mut d = Drops::new();
    let id = d.spawn([0.5, 0.5, 0.5], [0.0; 3], 1, 1, 0.0).unwrap();
    for _ in 0..180 {
        d.tick(DT, &stream, &stack_64);
    }
    let it = d.get(id).unwrap();
    assert!(it.pos[0] > 1.2 && it.pos[2] < 0.1, "pos={:?}", it.pos);
    assert!((it.vel[0] - 0.8).abs() < 0.05, "vx={}", it.vel[0]);
    assert!((it.vel[2] + 0.4).abs() < 0.05, "vz={}", it.vel[2]);
    assert!((it.pos[1] - 5.0 * SOURCE_H / 8.0).abs() < 0.03);
    assert_ne!(d.motion_state(id).flags & FLAG_IN_FLUID, 0);

    // 向上抛出水面脱离液体格后，清除 FLAG_IN_FLUID。
    let mut exit_d = Drops::new();
    let eid = exit_d
        .spawn([0.5, 0.96, 0.5], [0.0, 12.0, 0.0], 1, 1, 0.0)
        .unwrap();
    exit_d.tick(DT, &stream, &stack_64);
    assert!(exit_d.get(eid).unwrap().pos[1] >= 1.0);
    assert_eq!(exit_d.motion_state(eid).flags & FLAG_IN_FLUID, 0);
}

#[test]
fn vacuum_frame_keeps_inertial_accel_even_when_cell_reports_wet() {
    let wet_space = WaterPool {
        floor_y: -10,
        top_y: 10,
        flow: [4.0, 0.0],
        surface_offset: SOURCE_H,
    };
    let env = DropEnv::vacuum(FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0; 3],
        origin_accel_local: [0.0; 3],
        spin_local: [0.0, 0.0, 0.5],
        spin_accel_local: [0.0; 3],
    });
    let mut d = Drops::new();
    let id = d.spawn([10.0, 0.0, 0.0], [0.0; 3], 1, 1, 0.0).unwrap();
    for _ in 0..30 {
        d.tick_with_env(DT, &env, &wet_space, &stack_64);
    }
    let it = d.get(id).unwrap();
    // 绕 +Z 旋转的离心加速度应沿 +X（ω²r = 2.5），且不进入水流分支置 FLAG_IN_FLUID。
    assert!(it.vel[0] > 0.5, "缺失参考系加速度: {:?}", it.vel);
    assert_eq!(d.motion_state(id).flags & FLAG_IN_FLUID, 0);
}
