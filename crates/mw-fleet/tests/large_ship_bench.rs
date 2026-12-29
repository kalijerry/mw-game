//! 十万格大船基准：航行、整舱漫水、挖放及炮击的车队固定步耗时。
//! 运行 `cargo test --release --locked -p mw-fleet --test large_ship_bench -- --ignored --nocapture`。
//! 通过读档入口构造同一条船，便于在旧归集上限下测出可比的基线。

use mw_armor::shell::{ShellImpact, ShellKind};
use mw_fleet::{Catalog, Controls, Fleet, Heading, SpaceKey, Spaces, Tune, PHYSICS_HZ};
use mw_motion::{Pose, Quat};
use mw_physics::{BlockPhysicsDef, MaterialFamily, PhysicsRegistryBuilder, UniformMedium};
use mw_save::Writer;
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Registry, AIR,
};
use std::time::Instant;

const LENGTH: Coord = 180;
const WIDTH: Coord = 64;
const HEIGHT: Coord = 24;
const WING: Coord = 10;
const CELLS: usize = 104_176;
const HOLD: usize = 164_472;
const EDIT: BlockPos = BlockPos::new(LENGTH / 2, HEIGHT - 2, 0);

// 和独立服一样，经由按区块坐标排序的地形快照取格子。
struct Sea(std::collections::BTreeMap<ChunkPos, Chunk>);

impl BlockAccess for Sea {
    fn block(&self, at: BlockPos) -> Option<BlockId> {
        Some(self.chunk_ref(at.chunk())?.get(at.local()))
    }

    fn chunk_ref(&self, at: ChunkPos) -> Option<&Chunk> {
        self.0.get(&at)
    }
}

struct Case {
    sea: Sea,
    fleet: Fleet,
    spaces: Spaces,
    catalog: Catalog,
    key: SpaceKey,
    hull: BlockId,
    tick: u64,
}

impl Case {
    fn new(armored: bool, pose: Pose) -> Self {
        let name = if armored {
            "base:steel_hull_riveted"
        } else {
            "base:hull_benchmark"
        };
        let mut registry = Registry::new();
        let hull = registry.register(BlockDef::solid(name, 0)).unwrap();
        let core = registry
            .register(BlockDef::solid("base:vehicle_core", 0))
            .unwrap();
        let mut water = BlockDef::solid("base:water", 0);
        (water.solid, water.liquid) = (false, true);
        let water_id = registry.register(water).unwrap();

        let mut physics = PhysicsRegistryBuilder::new();
        physics
            .register_block_physics(
                name,
                BlockPhysicsDef::for_family(MaterialFamily::Metal).with_volume_fraction(0.20),
                "ship_benchmark",
            )
            .unwrap();
        let physics = physics.freeze().unwrap();
        let catalog =
            Catalog::read_with_physics(&registry, registry.len(), |_| false, Some(&physics));
        let mut sea = Sea(Default::default());
        for x in -4..=16 {
            for y in -6..=5 {
                let chunk = Chunk::filled(if y < 0 { water_id } else { AIR });
                for z in -4..=8 {
                    sea.0.insert(ChunkPos::new(x, y, z), chunk.clone());
                }
            }
        }
        let mut cells = Vec::with_capacity(CELLS);
        for x in 0..LENGTH {
            for y in 0..HEIGHT {
                for z in 0..WIDTH {
                    let end = x == 0 || x == LENGTH - 1;
                    if y < 2 || end || !(WING..WIDTH - WING).contains(&z) {
                        let block = if (x, y, z) == (0, HEIGHT - 1, WIDTH / 2) {
                            core
                        } else {
                            hull
                        };
                        cells.push((BlockPos::new(x, y, z), block));
                    }
                }
            }
        }
        assert_eq!(cells.len(), CELLS);
        let mut spaces = Spaces::new();
        let key = SpaceKey(0);
        spaces.restore(key, &cells, legacy_note(pose));
        let mut fleet = Fleet::new(Tune::default());
        fleet.set_medium_field(UniformMedium::overworld());
        assert!(fleet.restore(&spaces, &catalog).is_empty());
        fleet.control(
            key,
            Controls {
                manned: true,
                ..Controls::default()
            },
        );
        fleet.step(&sea, &mut spaces, &catalog, 0);
        Self {
            sea,
            fleet,
            spaces,
            catalog,
            key,
            hull,
            tick: 0,
        }
    }

    fn step(&mut self) {
        self.tick += 1;
        let now_ms = (self.tick * 1000).div_ceil(PHYSICS_HZ);
        let events = self
            .fleet
            .step(&self.sea, &mut self.spaces, &self.catalog, now_ms);
        assert!(events.gone.is_empty(), "船在基准中消失");
        assert!(self.fleet.status(self.key).is_some(), "船在基准中冻结");
    }

    fn edit_samples(&mut self, label: &str) {
        let mut remove = Vec::new();
        let mut place = Vec::new();
        let mut remove_step = Vec::new();
        let mut place_step = Vec::new();
        for _ in 0..5 {
            for (block, times, step_times) in [
                (AIR, &mut remove, &mut remove_step),
                (self.hull, &mut place, &mut place_step),
            ] {
                let start = Instant::now();
                self.spaces.get_mut(self.key).unwrap().set(EDIT, block);
                let out = self
                    .fleet
                    .edited(&mut self.spaces, &self.catalog, self.key, EDIT)
                    .expect("必须能挖放");
                times.push(elapsed_ms(start));
                assert!(out.gone.is_empty() && out.split.is_empty());
                self.step();
                step_times.push(elapsed_ms(start));
                assert_eq!(self.spaces.get(self.key).unwrap().get(EDIT), block);
            }
        }
        report(&format!("{label} 拆一格"), remove);
        report(&format!("{label} 放一格"), place);
        report(&format!("{label} 拆一格并推进一步"), remove_step);
        report(&format!("{label} 放一格并推进一步"), place_step);
    }

    fn flood_mass(&self) -> f32 {
        self.fleet.status(self.key).unwrap().telemetry.flood_mass
    }

    fn shell_samples(&mut self) {
        let mut times = Vec::new();
        for i in 1..=8 {
            assert!(self.fleet.shell(
                self.key,
                ShellImpact {
                    kind: ShellKind::Ap,
                    ray_origin: [i as f32 * 20.0 + 0.5, 5.5, -2.0],
                    ray_dir: [0.0, 0.0, 1.0],
                    impulse_mag: 20.0,
                    penetration: 3.0,
                    blast_radius: 0.0,
                    contact_duration_s: 0.01,
                },
            ));
            let start = Instant::now();
            self.step();
            times.push(elapsed_ms(start));
            assert!(
                self.fleet
                    .armor_state(self.key)
                    .is_some_and(|state| !state.is_clean()),
                "必须实际打伤装甲"
            );
        }
        report("钢甲单发炮击并推进一步", times);
        let state = self.fleet.armor_state(self.key).unwrap();
        println!(
            "炮击后损伤格 {}，断缝 {}",
            state.damaged_cell_count(),
            state.severed_seam_count()
        );
    }
}

fn legacy_note(pose: Pose) -> Vec<u8> {
    let mut note = Writer::new();
    note.str("vehicle").u8(1).u8(Heading::North.code());
    for axis in pose
        .at
        .into_iter()
        .chain(pose.turn.0)
        .chain(pose.velocity)
        .chain(pose.spin)
    {
        note.u64(axis.to_bits());
    }
    note.u32(0);
    note.finish()
}

fn elapsed_ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

fn report(label: &str, mut times: Vec<f64>) {
    times.sort_by(f64::total_cmp);
    let n = times.len();
    let mid = f64::midpoint(times[(n - 1) / 2], times[n / 2]);
    let p95 = times[(n * 95).div_ceil(100) - 1];
    println!(
        "{label}，{n} 次，中位 {mid:.3} ms，P95 {p95:.3} ms，最大 {:.3} ms",
        times[n - 1]
    );
}

fn steps(label: &str, case: &mut Case, count: usize) {
    let times = (0..count)
        .map(|_| {
            let start = Instant::now();
            case.step();
            elapsed_ms(start)
        })
        .collect();
    report(label, times);
}

#[test]
#[ignore = "用优化构建单独测量大船物理步和改格耗时"]
fn sail_flood_edit_and_hit() {
    assert_eq!(
        HOLD,
        ((LENGTH - 2) * (WIDTH - 2 * WING) * (HEIGHT - 3)) as usize
    );
    println!("船体 {CELLS} 格，敞舱舷缘以下 {HOLD} 格，{PHYSICS_HZ} Hz");
    let sail = Pose {
        at: [0.0, -19.0, 0.0],
        velocity: [6.0, 0.0, 0.0],
        ..Pose::REST
    };
    {
        let mut plain = Case::new(false, sail);
        plain.step();
        steps("无装甲航行物理步", &mut plain, 120);
        assert!(plain.fleet.pose(plain.key).unwrap().at[0] > 1.0);
        assert_eq!(plain.flood_mass(), 0.0);
        plain.edit_samples("无装甲");
    }
    {
        let pose = Pose {
            at: [0.0, -26.0, 0.0],
            turn: Quat::about([1.0, 0.0, 0.0], 2.0_f64.to_radians()),
            ..Pose::REST
        };
        let mut flooding = Case::new(false, pose);
        flooding.step();
        let first = flooding.flood_mass();
        assert!(first > 0.0, "整舱敞口应当已经开始灌水");
        steps("整舱漫水物理步", &mut flooding, 36);
        let last = flooding.flood_mass();
        assert!(
            last > first + 1_000.0,
            "舱室没有大量进水：{first} -> {last}"
        );
        println!("舱内水质量 {first:.1} -> {last:.1}");
    }
    let mut armored = Case::new(true, sail);
    armored.step();
    steps("装甲航行物理步", &mut armored, 120);
    assert_eq!(armored.flood_mass(), 0.0);
    armored.edit_samples("有装甲");
    armored.shell_samples();
}
