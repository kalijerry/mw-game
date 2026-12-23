//! 冶炼测试共用台架：不开世界，只喂方块事件、按游戏时间推进 `FactoryState`（单机与服务端共用）。
//! 摆结构、矿箱、物品管与冷却器。
#![allow(dead_code)]

use mw_factory_host::FactoryState;
use mw_logistics::store::{ItemStore, Tank};
use mw_logistics::Stack;
use mw_machine::Machine;
use mw_mod_logistics::site::Containers;
use mw_mod_machine::FurnaceDiag;
use mw_runtime::SimPool;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};
use std::sync::{Arc, RwLock};

/// 控制器位置。
pub const O: BlockPos = BlockPos::new(2, 4, 8);

pub fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    reg
}

fn open_state(reg: &Registry, store: Option<&mut DirStore>) -> (FactoryState, u64) {
    let (items, recipes) = mw_content::default_items().unwrap();
    FactoryState::open(reg, items, &recipes, 1, store).unwrap()
}

pub struct Site {
    pub reg: Registry,
    pub world: World,
    pub state: FactoryState,
    pub chests: Containers,
    pub now: u64,
    /// 给了就用它推进机器。
    pub pool: Option<SimPool>,
}

impl Site {
    pub fn open() -> Self {
        let reg = registry();
        let (state, now) = open_state(&reg, None);
        let mut world = World::new();
        for x in -1..=1 {
            for z in -1..=1 {
                world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
            }
        }
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
            now,
            pool: None,
        }
    }

    pub fn flush(&mut self) {
        let events = self.world.drain_events();
        let _ = self.state.on_events(&self.world, &events, &mut self.chests);
    }

    /// 只改方块，下一次 [`Self::flush`] 才交给工厂。
    pub fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at(d), id);
    }

    pub fn clear(&mut self, d: [i32; 3]) {
        self.world.set_block(at(d), AIR);
    }

    /// 三节冶炼结构：背面入口口（或外壳）、端盖出料口（或外壳），能量口接电缆与一档发电机。
    pub fn smelter(&mut self, ports: bool) {
        self.put([0, 0, 0], "smelter_controller_t1");
        for d in [[0, 1, 0], [0, -1, 0]] {
            self.put(d, "shell_t1");
        }
        self.put([0, 0, -1], if ports { "port_item_in" } else { "shell_t1" });
        self.put([0, 0, 1], "port_energy_t1");
        for k in 1..=3 {
            self.put([k, 0, 0], "smelter_chamber");
            for d in [[k, 1, 0], [k, -1, 0], [k, 0, 1], [k, 0, -1]] {
                self.put(d, "shell_t1");
            }
        }
        self.put([4, 0, 0], if ports { "port_item_out" } else { "shell_t1" });
        self.put([0, 0, 2], "cable");
        self.put([0, 0, 3], "generator");
    }

    /// 矿箱、两节物品管接入口口；出料口经两节物品管接二档冷却器，冷却器另有电与冷却液罐。
    pub fn line(&mut self) {
        for (d, name) in [
            ([0, 0, -3], "chest"),
            ([0, 0, -2], "pipe_t0"),
            ([5, 0, 0], "pipe_t0"),
            ([6, 0, 0], "pipe_t0"),
            ([7, 0, 0], "cooler_t2"),
            ([7, 0, 1], "cable_t2"),
            ([7, 0, 2], "generator_t2"),
            ([8, 0, 0], "fluid_pipe_t0"),
            ([9, 0, 0], "tank"),
        ] {
            self.put(d, name);
        }
        self.flush();
        assert!(self
            .state
            .conduits
            .set_arrow(&self.world, at([6, 0, 0]), at([7, 0, 0])));
        self.flush();
        self.pour([9, 0, 0], 1000);
        for d in [[0, 0, 3], [7, 0, 2]] {
            assert_eq!(self.fuel(d), 64);
        }
    }

    pub fn fuel(&mut self, d: [i32; 3]) -> u32 {
        self.state.industry.add_fuel(at(d), "coal", 64)
    }

    pub fn tank(&mut self, d: [i32; 3]) -> Arc<RwLock<Tank>> {
        self.chests.tanks().tank_at(&self.world, at(d)).unwrap()
    }

    pub fn pour(&mut self, d: [i32; 3], ml: u32) {
        let coolant = mw_content::chem_fluid_id("coolant").unwrap();
        self.tank(d).write().unwrap().fill(coolant, ml).unwrap();
    }

    /// 流体入口口接冷却液：控制器上方的壳换成 `port_fluid_in_t1`，经一节流体管接一只储罐。
    pub fn coolant_feed(&mut self, ml: u32) {
        self.put([0, 1, 0], "port_fluid_in_t1");
        self.put([0, 2, 0], "fluid_pipe_t0");
        self.put([0, 3, 0], "tank");
        self.flush();
        self.pour([0, 3, 0], ml);
    }

    /// 流体入口口罐里的冷却液毫升数。
    pub fn port_coolant(&self) -> u32 {
        self.state
            .industry
            .read_machine(at([0, 1, 0]), |m| m.tanks_in[0].read().unwrap().amount())
            .unwrap()
    }

    pub fn id(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    /// 往矿箱里放矿。
    pub fn stock(&mut self, ore: &[(&str, u32)]) {
        let chest = self.chests.chest_at(&self.world, at([0, 0, -3])).unwrap();
        for &(key, n) in ore {
            let item = self.id(key);
            chest.write().unwrap().give(Stack { item, count: n });
        }
    }

    pub fn chest_total(&mut self) -> u32 {
        let chest = self.chests.chest_at(&self.world, at([0, 0, -3])).unwrap();
        let total = chest.read().unwrap().total();
        total
    }

    pub fn command(&mut self, verb: &str, params: &str) -> Result<Vec<u8>, String> {
        let now = self.state.industry.now_ms();
        let line = format!("{verb} {} {} {} {params}", O.x, O.y, O.z);
        self.state.thermal.command(now, line.as_bytes())
    }

    pub fn fire(&mut self, batches: u32) {
        self.command("furnace_bricks", "1").unwrap();
        self.command("furnace_order", &format!("{batches} 1000"))
            .unwrap();
    }

    /// 宿主的一步：先交事件，再推进 `ms` 毫秒。
    pub fn step(&mut self, ms: u64) {
        self.flush();
        self.state
            .advance_scheduled(ms, self.pool.as_ref(), |_| {})
            .unwrap();
        self.now += ms;
    }

    /// 推进 `secs` 秒，每步 `step_ms` 毫秒。
    pub fn run(&mut self, step_ms: u64, secs: u64) {
        for _ in 0..secs * 1000 / step_ms {
            self.step(step_ms);
        }
    }

    pub fn furnace(&self) -> FurnaceDiag {
        self.state.thermal.snapshot().0[0].clone()
    }

    pub fn machine<R>(&mut self, d: [i32; 3], f: impl FnOnce(&mut Machine) -> R) -> R {
        self.state.industry.with_machine(at(d), f).unwrap()
    }

    pub fn count(&mut self, d: [i32; 3], out: bool, key: &str) -> u32 {
        let id = self.id(key);
        self.machine(d, |m| {
            if out {
                m.output.count(id)
            } else {
                m.input.count(id)
            }
        })
    }

    pub fn in_transit(&self) -> u32 {
        self.state.industry.pipes().in_transit()
    }

    /// 存档后用同一份世界、容器和时钟重开工厂，再喂一次区块加载事件。
    pub fn reopen(self, name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mw-host-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = self;
        let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
        store.begin_batch();
        assert!(s.state.save_domains(&mut store).is_empty());
        store.flush().unwrap();
        let (state, _) = open_state(&s.reg, Some(&mut store));
        s.state = state;
        s.state.align(s.now, &mut store).unwrap();
        let events = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
        s.state.on_events(&s.world, &events, &mut s.chests);
        let _ = std::fs::remove_dir_all(&dir);
        s
    }
}
