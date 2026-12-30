//! 按固定坐标登记真实加工机器，以一张星形电网运行确定性的生产序列。
use mw_machine::{Factory, ItemNames, MachineKind, MachineView, Mode, Plant, Recipe};
use mw_power::{FlowAllocator, Grid, GridSpec, Link, LinkKind, Port, Source, SourceKind};
use mw_save::paged_entries::page_of;
use mw_world::{BlockDef, BlockId, BlockPos, Coord, Registry, WorldEvent, AIR};
use std::collections::BTreeSet;
use std::sync::Arc;

const PER_BRANCH: usize = 1_000;
const POWER: u64 = 20;
const BATCH_MS: u64 = 1_000;
const STEP_MS: u64 = 1_400;
const FUEL: u64 = 150_000_000_000;
const BATCHES: u64 = 8;
const INPUT: u32 = 0;
const OUTPUT: u32 = 1;

#[derive(Clone, Copy)]
pub(crate) enum Stage {
    First,
    Unchanged,
    Sparse,
    Full,
}

impl Stage {
    pub(crate) const ALL: [Self; 4] = [Self::First, Self::Unchanged, Self::Sparse, Self::Full];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::First => "first",
            Self::Unchanged => "unchanged",
            Self::Sparse => "sparse",
            Self::Full => "full",
        }
    }
}

/// 用方块事件创建位置索引，支路直接输入电网，省去与机器域无关的体素和线缆几何。
pub(crate) struct Workload {
    count: usize,
    x_start: Coord,
    positions: Vec<BlockPos>,
    sparse: BTreeSet<usize>,
    events: Vec<WorldEvent>,
    pages: usize,
    sparse_pages: usize,
    block: BlockId,
    pub(crate) registry: Registry,
    pub(crate) names: Arc<[String]>,
    pub(crate) min: BlockPos,
    pub(crate) max: BlockPos,
}

impl Workload {
    pub(crate) fn new(count: usize) -> Self {
        let mut registry = Registry::new();
        let block = registry
            .register(BlockDef::solid("base:bench_press", 1))
            .expect("登记基准机器方块");
        let x_start = -(count as Coord) * 2;
        let positions: Vec<_> = (0..count)
            .map(|index| {
                let floor = (index / PER_BRANCH % 16) as Coord;
                BlockPos::new(x_start + index as Coord * 4, floor * 20 - 64, 0)
            })
            .collect();
        let sparse_count = count.div_ceil(100).min(10);
        let sparse: BTreeSet<_> = (0..sparse_count)
            .map(|i| i * count / sparse_count)
            .collect();
        let pages = positions
            .iter()
            .copied()
            .map(page_of)
            .collect::<BTreeSet<_>>()
            .len();
        assert!(pages <= mw_save::paged::MAX_PAGES);
        let sparse_pages = sparse
            .iter()
            .map(|&i| page_of(positions[i]))
            .collect::<BTreeSet<_>>()
            .len();
        let events = positions
            .iter()
            .map(|&pos| WorldEvent::BlockChanged {
                pos,
                old: AIR,
                new: block,
            })
            .collect();

        Self {
            count,
            x_start,
            min: positions[0],
            max: BlockPos::new(
                positions[count - 1].x,
                positions.iter().map(|p| p.y).max().unwrap(),
                0,
            ),
            positions,
            sparse,
            events,
            pages,
            sparse_pages,
            block,
            registry,
            names: Arc::from([
                String::from("base:bench_blank"),
                String::from("base:bench_plate"),
            ]),
        }
    }

    pub(crate) fn active_machines(&self, stage: Stage) -> usize {
        match stage {
            Stage::First | Stage::Unchanged => 0,
            Stage::Sparse => self.sparse.len(),
            Stage::Full => self.count,
        }
    }

    pub(crate) fn changed_pages(&self, stage: Stage) -> usize {
        match stage {
            Stage::First | Stage::Full => self.pages,
            Stage::Unchanged => 0,
            Stage::Sparse => self.sparse_pages,
        }
    }

    pub(crate) fn pages(&self) -> usize {
        self.pages
    }

    pub(crate) fn branches(&self) -> usize {
        self.count.div_ceil(PER_BRANCH)
    }

    pub(crate) fn factory(&self) -> Factory {
        let links = (1..=self.branches())
            .map(|branch| Link {
                a: 0,
                b: branch,
                capacity: PER_BRANCH as u64 * POWER,
                kind: LinkKind::Cable { rated_tier: 7 },
            })
            .collect();
        let mut grid = Grid::new(GridSpec {
            nodes: 1 + self.branches(),
            links,
            sources: vec![Source {
                port: Port {
                    node: 0,
                    tier: 7,
                    width: 100,
                    seq: 0,
                },
                priority: 0,
                max_output: self.count as u64 * POWER,
                kind: SourceKind::Fuel,
            }],
            stores: vec![],
        });
        grid.add_fuel(0, FUEL);
        let mut factory = Factory::new(Plant::new(grid, Box::new(FlowAllocator)));
        factory.machines.register(
            self.block,
            MachineKind {
                tier: 7,
                slots: 1,
                width: 1,
                input_cap: 64,
                output_cap: 64,
                tanks_in: vec![],
                tanks_out: vec![],
            },
        );
        factory
    }

    pub(crate) fn install(&self, factory: &mut Factory) {
        let drops = factory.machines.sync(
            &mut factory.plant,
            |pos| 1 + ((pos.x - self.x_start) / 4) as usize / PER_BRANCH,
            &self.events,
        );
        assert!(drops.is_empty());
    }

    pub(crate) fn stock(&self, factory: &mut Factory) {
        for (index, &pos) in self.positions.iter().enumerate() {
            let id = factory.machines.machine_at(pos).expect("已登记机器");
            let mut machine = factory.plant.machine_mut(id);
            let stock = initial_stock(index);
            assert_eq!(machine.input.insert(INPUT, stock), stock);
        }
    }

    pub(crate) fn advance(&self, factory: &mut Factory, stage: Stage) {
        let recipe = Recipe {
            id: 1,
            min_tier: 1,
            inputs: vec![(INPUT, 2)],
            outputs: vec![(OUTPUT, 1)],
            fluids: Default::default(),
            modes: vec![Mode {
                duration_ms: BATCH_MS,
                power: POWER,
            }],
        };
        let mut order = |index: usize| {
            let id = factory
                .machines
                .machine_at(self.positions[index])
                .expect("下单机器");
            factory
                .plant
                .machine_mut(id)
                .set_order(recipe.clone(), BATCHES, 0)
                .expect("登记基准配方");
        };
        match stage {
            Stage::First | Stage::Unchanged => return,
            Stage::Sparse => self.sparse.iter().copied().for_each(&mut order),
            Stage::Full => (0..self.count)
                .filter(|index| !self.sparse.contains(index))
                .for_each(&mut order),
        }
        let target = factory.plant.now_ms() + STEP_MS;
        factory.tick_to(target).expect("推进基准工场");
    }

    pub(crate) fn verify_production(&self, factory: &Factory, stage: Stage) {
        let mut energy = 0;
        for (index, &pos) in self.positions.iter().enumerate() {
            let sparse = self.sparse.contains(&index);
            let worked = match stage {
                Stage::First | Stage::Unchanged => 0,
                Stage::Sparse if sparse => STEP_MS,
                Stage::Sparse => 0,
                Stage::Full if sparse => 2 * STEP_MS,
                Stage::Full => STEP_MS,
            };
            let id = factory.machines.machine_at(pos).expect("核对机器位置");
            let machine = factory.plant.machine(id);
            let done = (worked / BATCH_MS) as u32;
            let running = u32::from(worked > 0);
            let started = done + running;
            assert_eq!(
                machine.input.count(INPUT),
                initial_stock(index) - 2 * started,
                "{pos:?}"
            );
            assert_eq!(machine.output.count(OUTPUT), done, "{pos:?}");
            assert_eq!(machine.output.reserved(OUTPUT), running, "{pos:?}");
            let batches = machine.batches();
            assert_eq!(batches.len(), running as usize, "{pos:?}");
            assert_eq!(
                batches.first().map(|b| b.progress_ms),
                (running > 0).then_some(worked % BATCH_MS),
                "{pos:?}"
            );
            assert_eq!(machine.energy_used(), worked * POWER, "{pos:?}");
            energy += worked * POWER;
        }
        assert_eq!(factory.plant.grid().fuel(0), FUEL - energy);
    }

    pub(crate) fn verify_restored(&self, live: &Factory, restored: &Factory) {
        assert_eq!(restored.plant.next_machine_id(), self.count);
        assert_eq!(restored.machines.parked().count(), 0, "恢复后仍有停放机器");
        for &pos in &self.positions {
            let id = |f: &Factory| f.machines.machine_at(pos).expect("机器位置索引");
            assert_eq!(
                live.plant.machine_state(id(live)),
                restored.plant.machine_state(id(restored)),
                "读回机器 {pos:?}"
            );
        }
    }
}

impl ItemNames for Workload {
    fn name(&self, id: u32) -> Option<String> {
        self.names.get(id as usize).cloned()
    }

    fn id(&self, name: &str) -> Option<u32> {
        self.names
            .iter()
            .position(|key| key == name)
            .map(|id| id as u32)
    }
}

fn initial_stock(index: usize) -> u32 {
    20 + (index % 11) as u32
}
