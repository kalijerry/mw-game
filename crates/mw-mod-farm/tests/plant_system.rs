//! 统一植物生长宿主集成测试：作物错峰、切分一致性、暗室光照、堆肥催熟与收获掉种。

use mw_mod_farm::host::{
    has_growth_light, CompostResult, Env, FarmHost, Grid, PlantBlock, PlotState,
};
use mw_runtime::local::Interval;
use mw_world::environment::{
    Environment, WeatherRegistry, DEFAULT_DAY_MS, WEATHER_CLEAR, WEATHER_RAIN,
};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, Precipitation, WorldEvent};
use mw_worldgen::water_tone::precipitation_at;
use std::collections::BTreeMap;

const WATER: BlockId = BlockId(2);
const STONE: BlockId = BlockId(3);
const TORCH: BlockId = BlockId(4);

#[derive(Default)]
struct TestGrid {
    chunks: BTreeMap<ChunkPos, Chunk>,
}

impl TestGrid {
    fn load(&mut self, pos: ChunkPos) -> &mut Chunk {
        self.chunks.entry(pos).or_default()
    }
    fn set(&mut self, pos: BlockPos, id: BlockId) {
        self.load(pos.chunk()).set(pos.local(), id);
    }
}

impl Grid for TestGrid {
    fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos)
    }
    fn is_water(&self, block: BlockId) -> bool {
        block == WATER
    }
    fn is_opaque(&self, block: BlockId) -> bool {
        block == STONE
    }
    fn light_emission(&self, block: BlockId) -> u8 {
        if block == TORCH {
            14
        } else {
            0
        }
    }
}

fn with_env<T>(f: impl FnOnce(Env<'_>) -> T) -> T {
    let weather = WeatherRegistry::new();
    let mut env = Environment::new(DEFAULT_DAY_MS).unwrap();
    env.advance_to(60_000, 7, &weather);
    let view = env.view(&weather);
    f(Env {
        seed: 7,
        weather: &weather,
        view: &view,
    })
}

fn irrigated_grid(pos: BlockPos) -> TestGrid {
    let mut g = TestGrid::default();
    g.load(ChunkPos::new(0, 0, 0));
    g.set(pos.offset([1, 0, 0]), WATER);
    g
}

#[test]
fn adjacent_crops_stagger_their_stage_durations_and_ignore_slicing() {
    let positions = [
        BlockPos::new(2, 0, 2),
        BlockPos::new(3, 0, 2),
        BlockPos::new(4, 0, 2),
        BlockPos::new(2, 0, 3),
        BlockPos::new(3, 0, 3),
        BlockPos::new(4, 0, 3),
    ];
    let mut grid = TestGrid::default();
    grid.set(BlockPos::new(3, 0, 4), WATER);
    let run = |steps: &[u64]| {
        let mut host = FarmHost::new();
        with_env(|env| {
            for pos in positions {
                host.till(pos, 0);
                host.plant_cell(pos, 0);
                host.refresh(&grid, env, pos, 0);
            }
            let mut from = 0;
            for &to in steps {
                host.step(
                    &grid,
                    env,
                    &[WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))],
                    Interval { from, to },
                );
                from = to;
            }
        });
        host
    };
    let once = run(&[10_000]);
    let sliced = run(&[500, 1_333, 4_000, 7_777, 10_000]);
    assert_eq!(once.save(), sliced.save());
    let dues: Vec<Option<u64>> = positions
        .iter()
        .map(|&p| match once.cell(p).and_then(|c| c.state) {
            Some(PlotState::Growing { due_ms, .. }) => Some(due_ms),
            _ => None,
        })
        .collect();
    let unique: std::collections::BTreeSet<_> = dues.iter().copied().collect();
    assert!(unique.len() >= 2, "相邻作物应错峰生长: {dues:?}");
}

#[test]
fn dark_room_pauses_crop_until_torch_or_sky_restores_light() {
    let pos = BlockPos::new(2, 0, 2);
    let crop = pos.offset([0, 1, 0]);
    let mut grid = irrigated_grid(pos);
    grid.set(crop.offset([0, 2, 0]), STONE);
    assert!(!has_growth_light(&grid, crop));

    let mut host = FarmHost::new();
    with_env(|env| {
        host.till(pos, 0);
        host.plant_cell(pos, 0);
        host.refresh(&grid, env, pos, 0);
        host.step(
            &grid,
            env,
            &[],
            Interval {
                from: 0,
                to: 15_000,
            },
        );
        assert_eq!(
            host.cell(pos).and_then(|c| c.state),
            Some(PlotState::Blocked(mw_crops::Block::Dark))
        );
        // 放火把补光（距作物 2 格，14 - 2 = 12 >= 7）
        grid.set(crop.offset([2, 0, 0]), TORCH);
        assert!(has_growth_light(&grid, crop));
        host.step(
            &grid,
            env,
            &[],
            Interval {
                from: 15_000,
                to: 16_000,
            },
        );
        assert!(matches!(
            host.cell(pos).and_then(|c| c.state),
            Some(PlotState::Growing { .. })
        ));
    });
    // 移除遮挡石块也恢复露天透光
    grid.set(crop.offset([2, 0, 0]), BlockId(0));
    assert!(!has_growth_light(&grid, crop));
    grid.set(crop.offset([0, 2, 0]), BlockId(0));
    assert!(has_growth_light(&grid, crop));
}

#[test]
fn harvest_with_drops_gives_one_or_two_seeds_deterministically() {
    let pos = BlockPos::new(2, 0, 2);
    let grid = irrigated_grid(pos);
    let mut saw_one = false;
    let mut saw_two = false;
    for seed in 0..32i64 {
        let mut host = FarmHost::new();
        with_env(|env| {
            host.till(pos, 0);
            host.plant_cell(pos, 0);
            host.refresh(&grid, env, pos, 0);
            host.step(
                &grid,
                env,
                &[],
                Interval {
                    from: 0,
                    to: 50_000,
                },
            );
        });
        let drops = host.harvest_with_drops(pos, seed, 50_000).unwrap();
        assert!(drops.produce >= 1);
        assert!((1..=2).contains(&drops.seeds));
        saw_one |= drops.seeds == 1;
        saw_two |= drops.seeds == 2;
    }
    assert!(saw_one && saw_two, "35% 概率应在 32 个种子内出现 1 与 2");
}

#[test]
fn dark_sapling_waits_and_refuses_compost_until_the_roof_is_gone() {
    let sapling = BlockPos::new(2, 1, 2);
    let roof = sapling.offset([0, 2, 0]);
    let mut grid = TestGrid::default();
    grid.set(roof, STONE);
    let mut host = FarmHost::new();
    with_env(|env| {
        host.plant_sapling_seeded(sapling, 0, env.seed);
        let step = |host: &mut FarmHost, grid: &TestGrid, from, to| {
            host.step(grid, env, &[], Interval { from, to });
        };
        step(&mut host, &grid, 0, 1_000);
        assert_eq!(
            host.sapling(sapling).and_then(|s| s.blocked),
            Some(PlantBlock::Dark)
        );
        assert_eq!(
            host.feed_sapling(sapling, 1_000, env.seed),
            CompostResult::NotApplicable,
            "暗处的树苗不吃堆肥"
        );
        grid.set(roof, BlockId(0));
        step(&mut host, &grid, 1_000, 2_000);
        assert_eq!(host.sapling(sapling).and_then(|s| s.blocked), None);
        assert_ne!(
            host.feed_sapling(sapling, 2_000, env.seed),
            CompostResult::NotApplicable
        );
    });
}

#[test]
fn rain_alone_waters_a_dry_plot_and_the_nutrient_survives_a_save() {
    let pos = BlockPos::new(2, 0, 2);
    let mut grid = TestGrid::default();
    grid.load(ChunkPos::new(0, 0, 0));
    // 挑一个此处下雨（而不是下雪或无降水）的种子。
    let seed = (0..1_000i64)
        .find(|&s| precipitation_at(s, 2, 2).at_height(0) == Precipitation::Rain)
        .unwrap();
    let weather = WeatherRegistry::new();
    let mut state = Environment::new(DEFAULT_DAY_MS).unwrap();
    let mut host = FarmHost::new();
    host.till(pos, 0);
    host.plant_cell(pos, 0);
    let mut step = |host: &mut FarmHost, sky: &str, from, to| {
        // 环境时钟走到本步终点再定天气，这一步读到的就是指定的天气。
        state.advance_to(to, seed as u64, &weather);
        state.set_weather(sky, &weather).unwrap();
        let view = state.view(&weather);
        let env = Env {
            seed,
            weather: &weather,
            view: &view,
        };
        let loaded = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
        host.refresh(&grid, env, pos, from);
        host.step(&grid, env, &loaded, Interval { from, to });
    };
    step(&mut host, WEATHER_CLEAR, 0, 1_000);
    assert_eq!(
        host.cell(pos).and_then(|c| c.state),
        Some(PlotState::Blocked(mw_crops::Block::Dry))
    );
    for t in 1..50 {
        step(&mut host, WEATHER_RAIN, t * 1_000, (t + 1) * 1_000);
    }
    let cell = host.cell(pos).unwrap();
    assert_eq!(cell.state, Some(PlotState::Mature), "只靠雨水也能长熟");
    assert_eq!(cell.nutrient, 96);
    let mut back = FarmHost::new();
    back.load(Some(&host.save())).unwrap();
    assert_eq!(back.cell(pos).map(|c| c.nutrient), Some(96));
}

#[test]
fn harvest_history_survives_save_and_is_cleared_with_farmland() {
    use mw_mod_farm::host::{decode, empty_farm, SharedSite};

    let pos = BlockPos::new(2, 0, 2);
    let grid = irrigated_grid(pos);
    let mut host = FarmHost::new();
    with_env(|env| {
        host.till(pos, 0);
        host.plant_cell(pos, 0);
        host.refresh(&grid, env, pos, 0);
        let time = Interval { from: 0, to: 50000 };
        host.step(&grid, env, &[], time);
    });
    host.harvest(pos, 50_000).unwrap();
    let mut loaded = FarmHost::new();
    loaded.load(Some(&host.save())).unwrap();
    let fresh = empty_farm(&SharedSite::new());
    let history = |f: &FarmHost| decode(&f.save(), &fresh).unwrap().extras.history;
    assert_eq!(history(&loaded)[&pos], ("wheat", 1));
    loaded.break_farmland(pos, 50_000).unwrap();
    assert!(history(&loaded).is_empty());
}
