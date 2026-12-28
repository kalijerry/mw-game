//! 钢板船的确定性和大船耗时。耗时那条默认不跑：
//! `cargo test --release -p mw-vehicle --test armor_scale -- --ignored --nocapture`
mod common;
use common::fill;
use mw_armor::shell::{ShellImpact, ShellKind};
use mw_armor::{ArmorState, ArmorTuning, CellInput, StripAxis};
use mw_motion::{Pose, Quat};
use mw_physics::{default_armor_material, MaterialId, UniformMedium};
use mw_vehicle::{calibrated_armor_budget, Cell, CraftId, Grid, Tune, World};
use std::time::Instant;

const PLATE: &str = "base:iron_hull_riveted";

/// 敞口铁船：底板横着铺、四舷竖着铺的铆接板。
fn hull(half: i32, height: i32, long: i32, decks: i32) -> (Grid, Vec<CellInput>) {
    let mut grid = Grid::new();
    let cell = Cell::block(1.0, 120.0);
    fill(&mut grid, [-half, 0, -long], [half, height, long], cell);
    for x in (-half + 1)..half {
        for y in (1..=height).filter(|y| y % decks != 0) {
            for z in (-long + 1)..long {
                grid.remove([x, y, z]);
            }
        }
    }
    let plates = grid.iter().map(|(c, _)| {
        let normal = match c {
            [x, y, z] if y % decks == 0 && x.abs() < half && z.abs() < long => [0, 1, 0],
            [x, _, _] if x.abs() == half => [1, 0, 0],
            _ => [0, 0, 1],
        };
        CellInput {
            cell: c,
            material: MaterialId(PLATE.to_owned()),
            axis: if normal[1] == 0 {
                StripAxis::Y
            } else {
                StripAxis::X
            },
            plate_normal: normal,
            thickness: 1.0,
            armor_def: default_armor_material(PLATE).expect("登记过"),
        }
    });
    let mut plates: Vec<CellInput> = plates.collect();
    plates.sort_by_key(|p| p.cell);
    (grid, plates)
}

fn afloat(grid: Grid, plates: &[CellInput]) -> (World, CraftId) {
    let mut world = World::new(1.0 / 120.0, Tune::default());
    world.set_medium_field(UniformMedium::overworld());
    let pose = Pose {
        at: [0.0, 80.0, 0.0],
        turn: Quat::IDENTITY,
        velocity: [0.0; 3],
        spin: [0.0; 3],
    };
    let id = world.add(grid, &pose).expect("放得下");
    let mut budget = calibrated_armor_budget();
    budget.max_vehicle_cells = budget.max_vehicle_cells.max(plates.len());
    let root = plates[0].cell;
    world
        .attach_armor(id, plates, root, budget, ArmorTuning::default())
        .expect("挂得上");
    (world, id)
}

fn shell(z: f32) -> ShellImpact {
    ShellImpact {
        kind: ShellKind::Ap,
        ray_origin: [40.0, 2.5, z],
        ray_dir: [-1.0, 0.0, 0.0],
        impulse_mag: 60.0,
        penetration: 5.0,
        blast_radius: 0.0,
        contact_duration_s: 0.01,
    }
}

fn volley(half: i32) -> ArmorState {
    let (grid, plates) = hull(half, 4, 12, 16);
    let (mut world, id) = afloat(grid, &plates);
    for z in [-3.5, 0.5, 4.5] {
        world.apply_shell_impacts(id, &[shell(z)]);
    }
    world.armor_state(id).expect("挂着装甲").clone()
}

#[test]
fn the_same_volley_leaves_the_same_damage() {
    let first = volley(4);
    assert!(!first.is_clean(), "要打出损伤来");
    assert_eq!(first, volley(4));
}

#[test]
#[ignore = "量耗时用"]
fn big_hulls_report_their_cost() {
    // 三艘分别约 4 千、2 万、10 万块钢板，大的靠多层甲板堆出来。
    for (half, height, long, decks) in [(12, 6, 48, 16), (16, 9, 80, 3), (30, 17, 90, 3)] {
        let (grid, plates) = hull(half, height, long, decks);
        let n = plates.len();
        let at = Instant::now();
        let (mut world, id) = afloat(grid, &plates);
        let attach = at.elapsed();
        let at = Instant::now();
        world.apply_shell_impacts(id, &[shell(0.5)]);
        let hit = at.elapsed();
        let cut = world.armor_state(id).map_or(0, |s| s.severed_seams().len());
        let at = Instant::now();
        world.apply_shell_impacts(id, &[shell(3.5)]);
        let again = at.elapsed();
        let at = Instant::now();
        world.step(&common::Land::sky());
        let step = at.elapsed();
        println!("钢板 {n}：挂载 {attach:?}，第一发 {hit:?}（断缝 {cut}），第二发 {again:?}，之后一步 {step:?}");
    }
}
