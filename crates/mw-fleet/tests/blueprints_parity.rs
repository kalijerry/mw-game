//! 飞艇高空平衡升限、跨宿主帧率确定性一致性与 `4000` 格增量编辑性能预算测试。
mod common;

use common::{Yard, FLOOR};
use mw_fleet::{Catalog, Controls, Heading, Kit, SpaceKey, Tune};
use mw_motion::{Pose, Quat};
use mw_physics::{AtmosphereProfile, PhysicsRegistryBuilder, DEFAULT_BASE_Y, DEFAULT_CUTOFF_ALT};
use mw_vehicle::{Cell, Cell3, Grid, Ground, MassCache, World as VehicleWorld};
use mw_world::{coord, BlockId, BlockPos, BlockRegistry, AIR};
use std::time::Instant;

struct EmptyAir;

impl Ground for EmptyAir {
    fn solid(&self, _: Cell3) -> bool {
        false
    }
    fn toughness(&self, _: Cell3) -> f32 {
        0.0
    }
    fn water(&self, _: Cell3, _: i32) -> Option<f32> {
        None
    }
    fn empty(&self, _: Cell3, _: Cell3) -> bool {
        true
    }
}

fn default_catalog(y: &Yard) -> Catalog {
    let phys = PhysicsRegistryBuilder::with_defaults().freeze().unwrap();
    let ground = [y.id("base:grass"), y.id("base:stone")];
    Catalog::read_with_physics(
        &y.registry,
        y.registry.len(),
        |b| ground.contains(&b),
        Some(&phys),
    )
}

fn deploy_plan(y: &mut Yard, id: &str, at: BlockPos) -> SpaceKey {
    let plan = mw_vehicle_plan::plan(id).unwrap();
    let cells: Vec<_> = plan.cells().collect();
    let kit = Kit::build(cells, plan.core(), &|n| y.registry.lookup(n)).unwrap();
    let free = |b: BlockId| b == AIR;
    y.fleet
        .deploy(
            &y.world,
            &mut y.spaces,
            &y.catalog,
            &kit,
            (at, Heading::North),
            &free,
        )
        .unwrap()
}

#[test]
fn airship_climbs_to_equilibrium_ceiling_and_descends_when_cooling() {
    let y = Yard::new();
    let cat = default_catalog(&y);
    let plan = mw_vehicle_plan::plan("airship").unwrap();
    let mut grid = Grid::new();
    for (cell, name) in plan.cells() {
        grid.set(cell, cat.cell(y.registry.lookup(name).unwrap()).unwrap());
    }
    let mut w = VehicleWorld::new(1.0 / 120.0, Tune::default());
    w.set_atmosphere(AtmosphereProfile::overworld());
    let start = Pose {
        at: [0.0, DEFAULT_BASE_Y, 0.0],
        turn: Quat::IDENTITY,
        velocity: [0.0; 3],
        spin: [0.0; 3],
    };
    let id = w.add(grid, &start).unwrap();
    let air = EmptyAir;
    w.control(
        id,
        Controls {
            throttle: 0.0,
            steer: 0.0,
            lift: 1.0,
            brake: false,
            manned: true,
        },
    );
    let mut max_y = DEFAULT_BASE_Y;
    for _ in 0..(120 * 120) {
        w.step(&air);
        max_y = max_y.max(w.pose(id).unwrap().at[1]);
    }
    assert!(max_y > DEFAULT_BASE_Y + 40.0 && max_y < DEFAULT_CUTOFF_ALT * 0.5);
    let peak_y = w.pose(id).unwrap().at[1];
    w.control(id, Controls::default());
    for _ in 0..(120 * 40) {
        w.step(&air);
    }
    let cooled_y = w.pose(id).unwrap().at[1];
    assert!(cooled_y < peak_y - 10.0, "{peak_y:.2} -> {cooled_y:.2}");
    eprintln!("airship ceiling: start={DEFAULT_BASE_Y:.1} peak={peak_y:.1} cooled={cooled_y:.1}");
}

#[test]
fn determinism_across_host_rates_and_mass_cache_perf_budget() {
    let run = |chunks: &[u64]| -> (u64, Pose) {
        let mut y = Yard::new();
        y.catalog = default_catalog(&y);
        let key = deploy_plan(&mut y, "car", BlockPos::new(0, coord(FLOOR + 1), 20));
        y.fleet.control(
            key,
            Controls {
                throttle: 1.0,
                steer: 0.2,
                lift: 0.0,
                brake: false,
                manned: true,
            },
        );
        let (mut ms, end) = (y.ms, y.ms + 3000);
        y.fleet.step(&y.world, &mut y.spaces, &y.catalog, ms);
        let mut i = 0usize;
        while ms < end {
            ms = (ms + chunks[i % chunks.len()]).min(end);
            y.fleet.step(&y.world, &mut y.spaces, &y.catalog, ms);
            i += 1;
        }
        (y.fleet.steps(), y.fleet.pose(key).unwrap())
    };
    let ((s30, p30), (s60, p60), (s120, p120)) =
        (run(&[33, 33, 34]), run(&[16, 17, 17]), run(&[50]));
    assert_eq!((s30, s60), (s60, s120));
    for k in 0..3 {
        assert!((p30.at[k] - p60.at[k]).abs() < 1e-6 && (p60.at[k] - p120.at[k]).abs() < 1e-6);
    }
    let mut grid = Grid::new();
    let block = Cell::block(0.55, 48.0);
    for i in 0..4000i32 {
        grid.set([i % 20, (i / 20) % 10, i / 200], block);
    }
    let mut cache = MassCache::from_grid(&grid);
    let t0 = Instant::now();
    for k in 0..200u32 {
        let next = if k % 2 == 0 {
            Cell::block(7.80, 96.0)
        } else {
            block
        };
        let old = grid.get([10, 5, 10]);
        cache.apply_cell([10, 5, 10], old, Some(&next));
        grid.set([10, 5, 10], next);
    }
    let us_per_edit = t0.elapsed().as_secs_f64() * 1_000_000.0 / 200.0;
    assert!(cache.snapshot().is_some());
    eprintln!("4000-cell MassCache incremental edit: {us_per_edit:.2} us/edit");
    assert!(us_per_edit < 1000.0, "edit too slow: {us_per_edit:.2} us");
}

fn air_yard(x_off: mw_world::Coord, h: mw_world::Coord) -> Yard {
    use mw_world::{Chunk, ChunkPos};
    let mut y = Yard::new();
    let cx0 = x_off.div_euclid(16);
    for x in cx0 - 2..=cx0 + 2 {
        for z in -3..=1 {
            for cy in h / 16 - 2..=h / 16 + 2 {
                y.world
                    .insert_chunk(ChunkPos::new(x, cy, z), Chunk::filled(AIR));
            }
        }
    }
    y
}

fn probe_craft(y: &mut Yard, model: &str, pos: BlockPos) -> (mw_fleet::Status, mw_motion::Pose) {
    let kit = Kit::of_plan(model, &y.registry).unwrap();
    let key = y
        .fleet
        .deploy(
            &y.world,
            &mut y.spaces,
            &y.catalog,
            &kit,
            (pos, Heading::North),
            &|b| b == AIR,
        )
        .unwrap();
    y.fleet.control(
        key,
        Controls {
            manned: true,
            throttle: 1.0,
            lift: 1.0,
            ..Default::default()
        },
    );
    for t in [0, 50] {
        y.fleet.step(&y.world, &mut y.spaces, &y.catalog, t);
    }
    (y.fleet.status(key).unwrap(), y.fleet.pose(key).unwrap())
}

#[test]
fn fleet_atmosphere() {
    use mw_fleet::{DimensionId, MediumTable, UniformMedium};
    let profile = AtmosphereProfile::overworld();
    // 覆盖原点所在 0 号区域与远端新开的 1 号区域（x = 40_960 > HOME）。
    for x_off in [0, 40_960] {
        for model in ["plane", "airship"] {
            let mut rows = Vec::new();
            for h in [32, 464, 1616] {
                let mut y = air_yard(x_off, h);
                let (s, pose) = probe_craft(&mut y, model, BlockPos::new(x_off, h, 0));
                let m = s.telemetry;
                let want = profile.air_density_at(f64::from(m.altitude)) as f32;
                assert!(
                    (m.rho_air - want).abs() < 1e-6,
                    "{model} x={x_off} h={h} want={want} got={}",
                    m.rho_air
                );
                println!(
                    "{model} x={x_off} {h} want={want} got={} thrust={} buoyant={} vz={}",
                    m.rho_air, m.total_thrust, s.buoyant, pose.velocity[2]
                );
                rows.push((m.rho_air, m.total_thrust, s.buoyant, pose.velocity[2]));
            }
            let (low, mid, vac) = (rows[0], rows[1], rows[2]);
            assert!(low.1 > mid.1 && mid.1 > 0.0, "{model} x={x_off}: {rows:?}");
            assert_eq!(vac.0, 0.0, "{model} x={x_off}: 真空密度应归零");
            assert_eq!(vac.1, 0.0, "{model} x={x_off}: 真空空气推进应归零");
            assert!(vac.3.abs() < 1e-4, "{model} x={x_off}: 真空不应加速向前");
            if model == "airship" {
                assert!(low.2 > mid.2 && mid.2 > 0.0, "airship x={x_off}: {rows:?}");
                assert_eq!(vac.2, 0.0, "airship x={x_off}: 真空浮力应归零");
            } else {
                assert!(low.3 < -0.5, "plane x={x_off}: 低空应正常加速起飞");
            }
        }
    }
    // 显式均匀介质设置与 clear_medium_field 回退 tune.air 在新区域同样保留。
    let mut y_uni = air_yard(40_960, 1616);
    y_uni.fleet.set_medium_field(UniformMedium::overworld());
    let (s_uni, _) = probe_craft(&mut y_uni, "plane", BlockPos::new(40_960, 1616, 0));
    assert!((s_uni.telemetry.rho_air - 0.026).abs() < 1e-6);
    assert!(s_uni.telemetry.total_thrust > 1000.0);
    // clear_medium_field 回退到均匀 tune.air。
    let mut y_clr = air_yard(40_960, 1616);
    y_clr.fleet.clear_medium_field();
    y_clr.fleet.tune_mut().air = 0.013;
    let (s_clr, _) = probe_craft(&mut y_clr, "plane", BlockPos::new(40_960, 1616, 0));
    assert!((s_clr.telemetry.rho_air - 0.013).abs() < 1e-6);
    // 多维度 MediumTable 透传至新开的远端区域。
    let orbit = DimensionId::new("base:orbit").unwrap();
    let mut table = MediumTable::default();
    table.set_dimension(orbit.clone(), AtmosphereProfile::vacuum(1.0));
    let mut y_dim = air_yard(40_960, 32);
    y_dim.fleet.set_medium_field(table);
    y_dim.fleet.set_dimension(orbit);
    let (s_dim, _) = probe_craft(&mut y_dim, "airship", BlockPos::new(40_960, 32, 0));
    assert_eq!(s_dim.telemetry.rho_air, 0.0);
    assert_eq!(s_dim.telemetry.total_thrust, 0.0);
    assert_eq!(s_dim.buoyant, 0.0);
}
