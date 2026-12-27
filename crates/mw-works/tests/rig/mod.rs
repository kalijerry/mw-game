//! 假库网和假厂房：厂房按秒干活，送料只认整批。

use std::collections::BTreeMap;

use mw_works::{Block, Floor, Io, Net, Step, Works};
use mw_world::{BlockDef, BlockPos, Chunk, World};

pub const ORE: u32 = 1;
pub const PLATE: u32 = 2;
pub const MOTOR: u32 = 3;
pub const GEAR: u32 = 4;
/// 比一台电机要的板还少，一份料得分几次塞。
const PORT: u64 = 3;

pub const DESK: BlockPos = BlockPos::new(0, 64, 0);

/// 1 矿 → 1 板，1 秒。
pub fn plate_step() -> Step {
    Step {
        inputs: vec![(ORE, 1)],
        outputs: vec![(PLATE, 1)],
        fluids_in: Vec::new(),
        fluids_out: Vec::new(),
        ms: 1_000,
        units: 1,
    }
}

/// 1 矿 → 1 齿轮，1 秒。
pub fn gear_step() -> Step {
    Step {
        outputs: vec![(GEAR, 1)],
        ..plate_step()
    }
}

/// 4 板 → 1 电机，2 秒。
fn motor_step() -> Step {
    Step {
        inputs: vec![(PLATE, 4)],
        outputs: vec![(MOTOR, 1)],
        fluids_in: Vec::new(),
        fluids_out: Vec::new(),
        ms: 2_000,
        units: 1,
    }
}

#[derive(Clone)]
struct Plant {
    floor: Floor,
    inside: BTreeMap<u32, u64>,
    out: u64,
    clock_ms: u64,
}

#[derive(Clone)]
pub struct Rig {
    pub works: Works,
    plants: Vec<Plant>,
    pub stock: BTreeMap<u32, u64>,
    pub restocks: BTreeMap<u32, u64>,
    pub feeds: BTreeMap<BlockPos, BlockPos>,
    /// 算好了排产。
    pub scheduled: bool,
}

struct Hands<'a> {
    plants: &'a mut Vec<Plant>,
    stock: &'a mut BTreeMap<u32, u64>,
    restocks: &'a mut BTreeMap<u32, u64>,
}

impl Io for Hands<'_> {
    fn stock(&mut self, _: BlockPos, item: u32) -> u64 {
        self.stock.get(&item).copied().unwrap_or(0)
    }

    fn take(&mut self, _: BlockPos, goods: &BTreeMap<u32, u64>) -> bool {
        if goods
            .iter()
            .any(|(i, n)| self.stock.get(i).unwrap_or(&0) < n)
        {
            return false;
        }
        for (item, n) in goods {
            *self.stock.get_mut(item).unwrap() -= n;
        }
        true
    }

    fn give(&mut self, _: BlockPos, item: u32, n: u64) -> u64 {
        *self.stock.entry(item).or_default() += n;
        n
    }

    /// 进料口一秒最多过 [`PORT`] 件。
    fn fill(&mut self, gate: BlockPos, item: u32, n: u64) -> u64 {
        let plant = self.plants.iter_mut().find(|p| p.floor.feeds == [gate]);
        let n = n.min(PORT);
        *plant.unwrap().inside.entry(item).or_default() += n;
        n
    }

    fn collect(&mut self, gate: BlockPos) -> Vec<(u32, u64)> {
        let plant = self.plants.iter_mut().find(|p| p.floor.takes == [gate]);
        let Some(plant) = plant.filter(|p| p.out > 0) else {
            return vec![];
        };
        let item = plant.floor.steps[0].outputs[0].0;
        let n = std::mem::take(&mut plant.out);
        *self.stock.entry(item).or_default() += n;
        vec![(item, n)]
    }

    fn restock(&mut self, _: BlockPos, item: u32, target: u64) -> bool {
        let asked = self.restocks.entry(item).or_default();
        *asked = target.max(*asked);
        false
    }
}

/// 真的把一张统筹台放进世界，由世界变化认出来。
fn placed_desk() -> Works {
    let mut blocks = mw_world::Registry::new();
    let desk = BlockDef::solid("base:works_desk", 0);
    let desk = blocks.register(desk).unwrap();
    let mut world = World::new();
    world.insert_chunk(DESK.chunk(), Chunk::default());
    world.set_block(DESK, desk);
    let mut works = Works::new(&blocks);
    let events = world.drain_events();
    works.apply(&world, &events);
    assert_eq!(works.block(DESK), Some(Block::Desk));
    works.set_power(DESK, true);
    works
}

impl Rig {
    pub fn new() -> Self {
        let mut rig = Self {
            works: placed_desk(),
            plants: vec![],
            stock: BTreeMap::new(),
            restocks: BTreeMap::new(),
            feeds: BTreeMap::new(),
            scheduled: false,
        };
        rig.add_floor(1, plate_step());
        rig.add_floor(2, motor_step());
        rig
    }

    pub fn add_floor(&mut self, x: i32, step: Step) -> BlockPos {
        let at = |z: i32| BlockPos::new(x.into(), 64, z.into());
        let floor = Floor {
            terminal: at(0),
            steps: vec![step],
            busy: false,
            stuck: false,
            feeds: vec![at(1)],
            takes: vec![at(2)],
        };
        self.plants.push(Plant {
            floor,
            inside: BTreeMap::new(),
            out: 0,
            clock_ms: 0,
        });
        at(0)
    }

    pub fn remove_floor(&mut self, terminal: BlockPos) {
        self.plants.retain(|p| p.floor.terminal != terminal);
    }

    /// 第 `x` 座厂已经收下、还没用掉的料。
    pub fn inside(&self, x: i32) -> u64 {
        let at = BlockPos::new(x.into(), 64, 0);
        let plant = self.plants.iter().find(|p| p.floor.terminal == at);
        plant.map_or(0, |p| p.inside.values().sum())
    }

    pub fn stocked(&self, item: u32) -> u64 {
        self.stock.get(&item).copied().unwrap_or(0)
    }

    /// 下一张 `qty` 件的总单。
    pub fn order(&mut self, item: u32, qty: u64) {
        while self.works.desk_view(DESK).unwrap().qty != qty {
            self.works.next_qty(DESK);
        }
        assert!(self.works.place(DESK, item));
    }

    pub fn run(&mut self, seconds: u32) {
        for _ in 0..seconds {
            self.plants.iter_mut().for_each(Plant::second);
            if self.works.due(1_000) == 0 {
                continue;
            }
            let floors = self.plants.iter().map(|p| p.floor.clone()).collect();
            let net = Net {
                desk: DESK,
                floors,
                scheduled: self.scheduled,
            };
            let mut hands = Hands {
                plants: &mut self.plants,
                stock: &mut self.stock,
                restocks: &mut self.restocks,
            };
            self.works.tick(&[net], &self.feeds, &mut hands);
        }
    }

    /// 走到条件成立，返回走了几秒；到时限还不成立就算失败。
    pub fn run_until(&mut self, limit: u32, done: impl Fn(&Self) -> bool) -> u32 {
        for second in 0..limit {
            if done(self) {
                return second;
            }
            self.run(1);
        }
        panic!("{limit} 秒内没做完：{:?}", self.works.desk_view(DESK));
    }
}

impl Plant {
    fn second(&mut self) {
        let step = &self.floor.steps[0];
        let (input, each) = step.inputs[0];
        let held = self.inside.entry(input).or_default();
        self.floor.busy = *held >= each;
        if !self.floor.busy {
            self.clock_ms = 0;
            return;
        }
        self.clock_ms += 1_000;
        if self.clock_ms >= step.ms {
            self.clock_ms = 0;
            *held -= each;
            self.out += step.outputs[0].1;
        }
    }
}
