//! 齿轮传动端到端测试夹具。

use mw_factory_host::FactoryState;
use mw_machine::GearFault;
use mw_world::{body, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

pub(super) const HOME: BlockPos = BlockPos::new(6, 4, 8);

pub(super) struct Yard {
    pub(super) reg: Registry,
    pub(super) world: World,
    pub(super) state: FactoryState,
    pub(super) chests: mw_mod_logistics::site::Containers,
}

impl Yard {
    pub(super) fn new() -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::whole_machines::register_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        reg.register(mw_world::BlockDef::solid("base:water", 0))
            .unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        for (x, z) in (-2..=2).flat_map(|x| (-2..=2).map(move |z| (x, z))) {
            for y in 0..=1 {
                world.insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
            }
        }
        world.drain_events();
        let chests = mw_mod_logistics::site::Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    pub(super) fn put(&mut self, at: BlockPos, name: &str) {
        let id = if name == "base:air" {
            AIR
        } else {
            self.reg
                .lookup(name)
                .unwrap_or_else(|| panic!("unknown block {name}"))
        };
        self.world.set_block_with(at, id, &self.reg);
        loop {
            let events = self.world.drain_events();
            if events.is_empty() {
                break;
            }
            body::mend(&mut self.world, &self.reg, &events);
            self.state.on_events(&self.world, &events, &mut self.chests);
        }
    }

    pub(super) fn put_all(&mut self, cells: &[([i32; 3], &str)]) {
        for &(delta, name) in cells {
            self.put(HOME.offset(delta), name);
        }
    }

    pub(super) fn feed_ore(&mut self, at: BlockPos, count: u32) {
        let ore = self.state.industry.items().id("copper_ore").unwrap().0;
        let got = self
            .state
            .industry
            .with_machine(at, |unit| unit.input.insert(ore, count));
        assert_eq!(got, Some(count), "failed to insert ore at {at:?}");
    }

    pub(super) fn dust(&self, at: BlockPos) -> u32 {
        let dust = self.state.industry.items().id("copper_dust").unwrap().0;
        self.state
            .industry
            .shop
            .read_machine(at, |unit| unit.output.count(dust))
            .unwrap_or(0)
    }

    pub(super) fn step_ms(&mut self, total_ms: u64, step: u64) {
        let mut done = 0;
        while done < total_ms {
            let dt = step.min(total_ms - done);
            self.state.advance(dt).unwrap();
            done += dt;
        }
    }

    pub(super) fn fault(&self, at: BlockPos) -> Option<GearFault> {
        self.state.industry.shop.factory.cables.gear_fault(at)
    }

    pub(super) fn rpm(&self, at: BlockPos) -> Option<f64> {
        self.state.industry.shop.factory.cables.gear_rpm(at)
    }
}

/// 基础传动串：水车 → 轴 → 大齿轮 → 斜对角小齿轮（-32 RPM）→ 转角齿轮 → 轴 → 粉碎机。
pub(super) fn build_base_train(y: &mut Yard) -> (BlockPos, BlockPos, BlockPos) {
    y.put_all(&[
        ([0, -1, 0], "base:water"),
        ([-1, -1, 0], "base:water"),
        ([0, 0, 0], "base:waterwheel_t0"),
        ([0, 0, 1], "base:gear_shaft:z"),
        ([0, 0, 2], "base:gear_large:z"),
        ([1, 1, 2], "base:gear_small:z"),
        ([1, 1, 3], "base:gear_corner_px_nz"),
        ([2, 1, 3], "base:gear_shaft:x"),
        ([3, 1, 3], "base:crusher"),
    ]);
    (HOME, HOME.offset([0, 0, 2]), HOME.offset([3, 1, 3]))
}
