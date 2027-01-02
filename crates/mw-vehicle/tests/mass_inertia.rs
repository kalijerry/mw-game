//! 平行轴惯量张量、增量质量缓存一致性与 4000 格单格编辑耗时测试。
use mw_vehicle::{CargoMassDelta, Cell, Grid, Mass, MassCache, Part};
use std::time::Instant;

fn full_recompute(grid: &Grid) -> Mass {
    let mut sum_m = 0.0f64;
    let mut sum_mr = [0.0f64; 3];
    for (c, cell) in grid.iter() {
        let w = f64::from(cell.mass);
        let p = c.map(|v| f64::from(v) + 0.5);
        sum_m += w;
        for i in 0..3 {
            sum_mr[i] += w * p[i];
        }
    }
    for d in grid.cargo() {
        let w = f64::from(d.mass);
        let p = d.position();
        sum_m += w;
        for i in 0..3 {
            sum_mr[i] += w * p[i];
        }
    }
    let g = sum_mr.map(|v| v / sum_m);
    let mut t = [0.0f64; 6];
    for (c, cell) in grid.iter() {
        let w = f64::from(cell.mass);
        let [x, y, z] = std::array::from_fn(|i| f64::from(c[i]) + 0.5 - g[i]);
        let i_self = w * mw_vehicle::self_inertia_factor(f64::from(cell.volume_fraction));
        t[0] += i_self + w * (y * y + z * z);
        t[1] += i_self + w * (x * x + z * z);
        t[2] += i_self + w * (x * x + y * y);
        t[3] -= w * x * y;
        t[4] -= w * x * z;
        t[5] -= w * y * z;
    }
    for d in grid.cargo() {
        let w = f64::from(d.mass);
        let p = d.position();
        let [x, y, z] = std::array::from_fn(|i| p[i] - g[i]);
        t[0] += w * (y * y + z * z);
        t[1] += w * (x * x + z * z);
        t[2] += w * (x * x + y * y);
        t[3] -= w * x * y;
        t[4] -= w * x * z;
        t[5] -= w * y * z;
    }
    Mass {
        mass: sum_m as f32,
        center: g.map(|v| v as f32),
        inertia: t.map(|v| v as f32),
    }
}

fn assert_mass_close(actual: Mass, expected: Mass, tol: f32, ctx: &str) {
    assert!(
        (actual.mass - expected.mass).abs() < tol,
        "{ctx}: mass actual={} expected={}",
        actual.mass,
        expected.mass
    );
    for i in 0..3 {
        assert!(
            (actual.center[i] - expected.center[i]).abs() < tol,
            "{ctx}: center[{i}] actual={} expected={}",
            actual.center[i],
            expected.center[i]
        );
    }
    for i in 0..6 {
        assert!(
            (actual.inertia[i] - expected.inertia[i]).abs() < tol,
            "{ctx}: inertia[{i}] actual={} expected={}",
            actual.inertia[i],
            expected.inertia[i]
        );
    }
}

#[test]
fn parallel_axis_two_solid_cubes_exact() {
    let mut g = Grid::new();
    let cube = Cell::block(2.0, 50.0);
    g.set([-3, 0, 0], cube);
    g.set([3, 0, 0], cube);
    let m = g.mass().unwrap();
    // 格子坐标 `[-3, 0, 0]` 与 `[3, 0, 0]` 的中心分别是 `[-2.5, 0.5, 0.5]` 与 `[3.5, 0.5, 0.5]`，
    // 质心相对二者对称偏移 ±3.0。
    let expected = Mass {
        mass: 4.0,
        center: [0.5, 0.5, 0.5],
        inertia: [
            2.0 * (2.0 / 6.0),
            2.0 * (2.0 / 6.0 + 2.0 * 9.0),
            2.0 * (2.0 / 6.0 + 2.0 * 9.0),
            0.0,
            0.0,
            0.0,
        ],
    };
    assert_mass_close(m, expected, 1e-4, "two solid cubes");
}

#[test]
fn incremental_updates_and_cargo_deltas_match_full_recompute() {
    let mut g = Grid::new();
    let mut seed = 0x5EED_CAFE_1234_5678u64;
    let mut next_u64 = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        seed
    };

    for x in -2..=3 {
        for z in -1..=2 {
            let m = 0.25 + (next_u64() % 20) as f32 * 0.35;
            let vf = 0.2 + (next_u64() % 9) as f32 * 0.1;
            g.set([x, 0, z], Cell::block(m, 40.0).with_physics(vf, 1.0, true));
        }
    }
    g.set_cargo(vec![
        CargoMassDelta {
            cell: [1, 1, 0],
            mass: 4.5,
            local_offset: [0.1, -0.2, 0.25],
        },
        CargoMassDelta {
            cell: [-2, 0, 2],
            mass: 1.75,
            local_offset: [-0.15, 0.3, -0.1],
        },
    ]);

    for step in 0..100 {
        let x = (next_u64() % 9) as i32 - 4;
        let y = (next_u64() % 5) as i32 - 1;
        let z = (next_u64() % 9) as i32 - 4;
        let op = next_u64() % 4;
        match op {
            0 | 1 => {
                let m = 0.1 + (next_u64() % 50) as f32 * 0.15;
                let vf = 0.1 + (next_u64() % 10) as f32 * 0.1;
                let part = if step % 7 == 0 {
                    Part::Envelope
                } else {
                    Part::Block
                };
                g.set(
                    [x, y, z],
                    Cell::part(m, 30.0, part).with_physics(vf.min(1.0), 1.1, true),
                );
            }
            2 => {
                g.remove([x, y, z]);
            }
            _ => {
                let m = 0.5 + (next_u64() % 30) as f32 * 0.2;
                let old_c = CargoMassDelta {
                    cell: [x, y, z],
                    mass: m,
                    local_offset: [0.0, 0.2, -0.1],
                };
                let mut cargo = g.cargo().to_vec();
                if cargo.len() > 4 {
                    cargo.remove(0);
                }
                cargo.push(old_c);
                g.set_cargo(cargo);
            }
        }
        let cached = g.mass().unwrap();
        let exact = full_recompute(&g);
        assert_mass_close(cached, exact, 1e-4, &format!("step {step}"));
    }

    // 独立验证 `MassCache::apply_cargo` 增量更新与全量重算一致。
    let mut cache = MassCache::from_grid(&g);
    let added = CargoMassDelta {
        cell: [3, 2, -2],
        mass: 6.25,
        local_offset: [0.25, -0.1, 0.05],
    };
    cache.apply_cargo(None, Some(&added));
    let mut cargo = g.cargo().to_vec();
    cargo.push(added);
    g.set_cargo(cargo);
    assert_mass_close(
        cache.snapshot().unwrap(),
        full_recompute(&g),
        1e-4,
        "apply_cargo",
    );
}

#[test]
fn single_cell_edit_on_4000_cell_grid_is_sub_millisecond() {
    let mut g = Grid::new();
    let solid = Cell::block(2.4, 80.0);
    for x in 0..20 {
        for y in 0..10 {
            for z in 0..20 {
                g.set([x, y, z], solid);
            }
        }
    }
    assert_eq!(g.len(), 4000);
    let _ = g.recompute_mass().unwrap();

    let heavy = Cell::block(7.8, 90.0);
    let rounds = 200u32;
    let start = Instant::now();
    for i in 0..rounds {
        let cell = [(i % 20) as i32, ((i / 20) % 10) as i32, 0];
        let _ = g.set(cell, if i % 2 == 0 { heavy } else { solid });
        let _ = g.mass().unwrap();
    }
    let avg_ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(rounds);
    println!("4000-cell incremental edit + mass snapshot avg: {avg_ms:.6} ms (rounds={rounds})");
    assert!(
        avg_ms <= 1.0,
        "4000-cell single-cell edit must be <= 1.0 ms, got {avg_ms:.6} ms"
    );
}

#[test]
fn from_cells_matches_full_recompute_without_repeated_rebuilds() {
    let entries = (0..600).map(|i| {
        let pos = [i % 20, (i / 20) % 10, i / 200];
        let mass = 0.5 + (i % 7) as f32 * 0.4;
        let vf = 0.25 + (i % 4) as f32 * 0.25;
        (pos, Cell::block(mass, 60.0).with_physics(vf, 1.0, true))
    });
    let g = Grid::from_cells(entries);
    assert_eq!(g.len(), 600);
    assert_eq!(g.mass_cache().edits_since_recompute(), 0);
    assert!(!g.mass_cache().needs_rebuild());
    assert_mass_close(g.mass().unwrap(), full_recompute(&g), 1e-4, "from_cells");
}
