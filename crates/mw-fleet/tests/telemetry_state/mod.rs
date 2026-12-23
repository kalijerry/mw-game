//! 气囊热量与破损舱状态的存档/重载对照测试与共用场地构造。
mod edge_cases;

use super::common::{Shelf, Yard};
use mw_fleet::{decode_note, Controls, Fleet, Heading, SpaceKey, Spaces, Tune, NOTE_VERSION};
use mw_space_store::SaveLedger;
use mw_world::{from_i64, BlockPos, BlockRegistry, ChunkPos, AIR};

pub(super) fn at_pos(x: i64, y: i64, z: i64) -> BlockPos {
    BlockPos::new(
        from_i64(x).unwrap(),
        from_i64(y).unwrap(),
        from_i64(z).unwrap(),
    )
}

pub(super) fn chunk_of_pos(p: [f64; 3]) -> ChunkPos {
    let c = |v: f64| from_i64((v / 16.0).floor() as i64).unwrap();
    ChunkPos::new(c(p[0]), c(p[1]), c(p[2]))
}

fn clone_spaces(spaces: &mut Spaces, registry: &dyn BlockRegistry) -> Spaces {
    let mut shelf = Shelf::default();
    let mut ledger = SaveLedger::default();
    spaces.save(&mut shelf, &mut ledger, registry).unwrap();
    let (loaded, _, bad) = Spaces::load(&mut shelf, registry).unwrap();
    assert!(bad.is_empty());
    loaded
}

pub(super) fn build_airship_at(y: &mut Yard, ox: i64) -> SpaceKey {
    let core = y.id("base:vehicle_core");
    let iron = y.id("base:iron_block");
    let burner = y.id("base:vehicle_burner");
    let env = y.id("base:vehicle_envelope");
    for x in -1..=1 {
        for z in -1..=1 {
            let b = if x == 0 && z == 0 { core } else { iron };
            y.set(at_pos(ox + x, 34, z), b);
        }
    }
    y.set(at_pos(ox, 35, 0), burner);
    for x in -4..=4 {
        for yy in 36..=44 {
            for z in -4..=4 {
                let shell = x == -4 || x == 4 || yy == 36 || yy == 44 || z == -4 || z == 4;
                if shell {
                    y.set(at_pos(ox + x, yy, z), env);
                }
            }
        }
    }
    let key = y.launch(at_pos(ox, 34, 0), Heading::North).unwrap();
    y.fleet.control(
        key,
        Controls {
            manned: true,
            brake: false,
            ..Controls::default()
        },
    );
    key
}

pub(super) fn build_breached_boat_at(y: &mut Yard, ox: i64) -> SpaceKey {
    let planks = y.id("base:planks");
    let iron = y.id("base:iron_block");
    let core = y.id("base:vehicle_core");
    let water = y.id("base:water");
    for x in -4..=4 {
        for z in -6..=6 {
            for yy in 10..=15 {
                let floor = yy == 10;
                let wall = x == -4 || x == 4 || z == -6 || z == 6;
                if !floor && !wall {
                    continue;
                }
                let b = if x == 0 && yy == 11 && z == 6 {
                    core
                } else if floor && (x == -2 || x == 2) {
                    iron
                } else {
                    planks
                };
                y.set(at_pos(ox + x, yy, z), b);
            }
        }
    }
    let key = y.launch(at_pos(ox, 11, 6), Heading::North).unwrap();
    for x in -9..=9 {
        for z in -9..=9 {
            for yy in 4..=13 {
                y.set(at_pos(ox + x, yy, z), water);
            }
        }
    }
    y.run(0.1);
    let breach = at_pos(0, -1, -6);
    y.spaces.get_mut(key).unwrap().set(breach, AIR);
    y.fleet.edited(&mut y.spaces, &y.catalog, key, breach);
    y.run(3.0);
    key
}

fn compare_continuous_vs_restored(y: &mut Yard, key: SpaceKey, save_ms: u64, expect_heat: bool) {
    let mut spaces_a = clone_spaces(&mut y.spaces, &y.registry);
    let mut spaces_b = clone_spaces(&mut y.spaces, &y.registry);
    let mut restored = Fleet::new(Tune::default());
    assert!(restored
        .restore_in(&spaces_b, &y.catalog, "base:main")
        .is_empty());

    let (mut lost_a, mut lost_b) = (0usize, 0usize);
    let (mut max_dm, mut max_df, mut max_dd, mut max_dh, mut max_dp) =
        (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f64);
    for step in 0..101 {
        let now = save_ms + 10 + step * 20;
        lost_a += y
            .fleet
            .step(&y.world, &mut spaces_a, &y.catalog, now)
            .lost
            .len();
        lost_b += restored
            .step(&y.world, &mut spaces_b, &y.catalog, now)
            .lost
            .len();
        assert_eq!(lost_a, lost_b, "step {step}: lost count mismatch");

        let sa = y.fleet.status(key).unwrap();
        let sb = restored.status(key).unwrap();
        let pa = y.fleet.pose(key).unwrap();
        let pb = restored.pose(key).unwrap();
        max_dm = max_dm.max((sa.mass - sb.mass).abs());
        max_df = max_df.max((sa.telemetry.flood_mass - sb.telemetry.flood_mass).abs());
        max_dd = max_dd.max((sa.telemetry.displacement - sb.telemetry.displacement).abs());
        max_dh = max_dh.max((sa.heat - sb.heat).abs());
        max_dp = max_dp.max(
            (0..3)
                .map(|i| (pa.at[i] - pb.at[i]).abs())
                .fold(0.0, f64::max),
        );
        if expect_heat {
            assert!(sb.heat > 0.5, "step {step}: lost heat {}", sb.heat);
        }
    }
    assert!(max_dm < 1e-3, "max mass diff {max_dm}");
    assert!(max_df < 1e-3, "max flood diff {max_df}");
    assert!(max_dd < 1e-2, "max disp diff {max_dd}");
    assert!(max_dh < 0.01, "max heat diff {max_dh}");
    assert!(max_dp < 1e-3, "max pos diff {max_dp}");
}

#[test]
fn airship_heat_survives_save_and_restore_without_crashing() {
    let mut y = Yard::new();
    let key = build_airship_at(&mut y, 0);
    y.run(10.0);
    let st = y.fleet.status(key).unwrap();
    assert!(st.heat > 0.5, "expected hot airship, got {}", st.heat);
    let save_ms = y.ms;
    y.fleet.write_notes_at(&mut y.spaces, save_ms, "base:main");
    compare_continuous_vs_restored(&mut y, key, save_ms, true);
}

#[test]
fn breached_boat_flood_survives_save_and_restore() {
    let mut y = Yard::new();
    let key = build_breached_boat_at(&mut y, 0);
    let st = y.fleet.status(key).unwrap();
    assert!(st.telemetry.flood_mass > 1.0);
    let save_ms = y.ms;
    y.fleet.write_notes_at(&mut y.spaces, save_ms, "base:main");
    let note = decode_note(y.spaces.get(key).unwrap().note())
        .unwrap()
        .unwrap();
    assert_eq!(note.version, NOTE_VERSION);
    let hydro = note.hydro().unwrap().expect("mw:hydro written");
    assert!(hydro.hold_volumes.iter().copied().sum::<f32>() > 1.0);
    assert!(!note.memory.breached.is_empty());
    compare_continuous_vs_restored(&mut y, key, save_ms, false);
}
