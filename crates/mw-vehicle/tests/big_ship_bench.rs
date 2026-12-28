//! 大船测速（#5878）：带隔舱和甲板的钢壳船，量造船、物理步、改一格、装甲挂接与齐射耗时。
//!
//! 默认忽略，手动跑：
//! `cargo test --release -p mw-vehicle --test big_ship_bench -- --ignored --nocapture`
//! 只走公开接口，不改任何规则。
use mw_armor::shell::{ShellImpact, ShellKind};
use mw_armor::{ArmorTuning, CellInput, StripAxis};
use mw_motion::Pose;
use mw_physics::{ArmorMaterialDef, MaterialId, UniformMedium};
use mw_vehicle::{calibrated_armor_budget, Cell, Cell3, Grid, Ground, Tune, World};
use std::time::Instant;

/// 与游戏一致：每秒 120 步。
const DT: f32 = 1.0 / 120.0;
/// 长、宽、高（格）。
const SIZES: [[i32; 3]; 4] = [[50, 9, 8], [80, 17, 12], [130, 29, 18], [190, 52, 32]];
const BULKHEAD_EVERY: i32 = 8;
const DECK_EVERY: i32 = 6;

struct Sea;

impl Ground for Sea {
    fn solid(&self, at: Cell3) -> bool {
        at[1] < -80
    }
    fn toughness(&self, _: Cell3) -> f32 {
        1e9
    }
    fn water(&self, _: Cell3, _: i32) -> Option<f32> {
        Some(0.0)
    }
}

/// x 为长，y 为高，z 为宽。返回每一格和它所在板面的法向与铺设方向。
fn plates([l, w, h]: [i32; 3]) -> Vec<(Cell3, [i8; 3], StripAxis)> {
    let mut out = Vec::new();
    for x in 0..l {
        for y in 0..h {
            for z in 0..w {
                let plate = if z == 0 || z == w - 1 {
                    Some(([0, 0, if z == 0 { -1 } else { 1 }], StripAxis::X))
                } else if y == 0 || y == h - 1 || y % DECK_EVERY == 0 {
                    Some(([0, if y == 0 { -1 } else { 1 }, 0], StripAxis::X))
                } else if x % BULKHEAD_EVERY == 0 || x == l - 1 {
                    Some(([if x == 0 { -1 } else { 1 }, 0, 0], StripAxis::Z))
                } else {
                    None
                };
                if let Some((normal, axis)) = plate {
                    out.push(([x, y, z], normal, axis));
                }
            }
        }
    }
    out
}

fn ms(from: Instant) -> f64 {
    from.elapsed().as_secs_f64() * 1e3
}

/// 走 `n` 步，返回中位与最大耗时（毫秒）。
fn steps(world: &mut World, n: usize) -> (f64, f64) {
    let mut t: Vec<f64> = (0..n)
        .map(|_| {
            let start = Instant::now();
            world.step(&Sea);
            ms(start)
        })
        .collect();
    t.sort_by(f64::total_cmp);
    (t[n / 2], t[n - 1])
}

fn run(size: [i32; 3]) {
    let plates = plates(size);
    let steel = Cell::block(7.8 * 0.20, 120.0).with_physics(0.20, 1.05, true);
    let mut grid = Grid::new();
    for (at, ..) in &plates {
        grid.set(*at, steel);
    }
    println!("== 长宽高 {size:?}，{} 格", grid.len());

    let mut world = World::new(DT, Tune::default());
    world.set_medium_field(UniformMedium::overworld());
    let draft = f64::from(size[2]) * 0.4;
    let pose = Pose {
        at: [0.0, -draft, 0.0],
        ..Pose::REST
    };
    let start = Instant::now();
    let id = match world.add(grid, &pose) {
        Ok(id) => id,
        Err(e) => return println!("放不进去：{e:?}"),
    };
    println!("造船 {:.1} ms", ms(start));
    let (mid, max) = steps(&mut world, 120);
    println!("航行物理步 中位 {mid:.2} ms，最大 {max:.2} ms");

    // 改一格：拆掉、放回舷侧最高处附近的一格。
    let at = [size[0] / 2, size[2] - 2, 0];
    assert!(
        world.grid(id).is_some_and(|g| g.get(at).is_some()),
        "要改的格子应当在船上"
    );
    for (name, cell) in [("拆一格", None), ("放一格", Some(steel))] {
        let start = Instant::now();
        let done = world.edit(id, at, cell);
        println!(
            "{name} {:.1} ms{}",
            ms(start),
            if done.is_ok() { "" } else { "（被拒）" }
        );
    }

    let def = ArmorMaterialDef::baseline_steel();
    let inputs: Vec<CellInput> = plates
        .iter()
        .map(|&(cell, plate_normal, axis)| CellInput {
            cell,
            material: MaterialId::new("hull_steel").expect("合法材料标识"),
            axis,
            plate_normal,
            thickness: 1.0,
            armor_def: def,
        })
        .collect();
    let mut budget = calibrated_armor_budget();
    budget.max_vehicle_cells = inputs.len();
    budget.max_codec_entries = inputs.len() * 4;
    let start = Instant::now();
    match world.attach_armor(id, &inputs, plates[0].0, budget, ArmorTuning::default()) {
        Ok(()) => println!("挂装甲 {:.1} ms", ms(start)),
        Err(e) => return println!("挂装甲失败：{e}"),
    }

    // 八发一齐，打在舷侧水线下。
    let shots: Vec<ShellImpact> = (0..8)
        .map(|i| ShellImpact {
            kind: ShellKind::Ap,
            ray_origin: [(size[0] * (i + 1) / 9) as f32 + 0.5, 1.5, -2.0],
            ray_dir: [0.0, 0.0, 1.0],
            impulse_mag: 20.0,
            penetration: 3.0,
            blast_radius: 0.0,
            contact_duration_s: 0.01,
        })
        .collect();
    let (mut first, mut worst) = (0.0, 0.0_f64);
    for round in 0..6 {
        let start = Instant::now();
        let report = world.apply_shell_impacts(id, &shots);
        let took = ms(start);
        if round == 0 {
            first = took;
        }
        worst = worst.max(took);
        if report.collider_rebuilt {
            println!("第 {} 轮重建了碰撞外形", round + 1);
        }
    }
    let cut = world.armor_state(id).map_or(0, |s| s.severed_seam_count());
    println!("八发齐射 首轮 {first:.1} ms，最慢 {worst:.1} ms，断缝 {cut}");
    let (mid, max) = steps(&mut world, 120);
    let flood = world.hydro_status(id).map_or(0.0, |h| h.flood_mass);
    let start = Instant::now();
    let done = world.edit(id, at, None);
    let note = if done.is_ok() { "" } else { "（被拒）" };
    println!("中弹后拆一格 {:.1} ms{note}", ms(start));
    println!("中弹后物理步 中位 {mid:.2} ms，最大 {max:.2} ms，进水质量 {flood:.0}");
}

#[test]
#[ignore = "测速，手动跑"]
fn big_ship_bench() {
    SIZES.into_iter().for_each(run);
}
