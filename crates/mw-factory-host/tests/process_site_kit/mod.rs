//! 工艺结构宿主集成测试（#6051）共用夹具。
#![allow(dead_code)]

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_mod_structure::PROCESS_SAMPLE_CTRL;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

pub const CTRL: BlockPos = BlockPos::new(10, 4, 10);

pub fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    let mut slots = reg.texture_slots();
    for name in mw_mod_structure::KILN_BLOCKS {
        let def = slots.solid(name, mw_world::TextureLayout::Faced).unwrap();
        reg.register(def).unwrap();
    }
    reg.register(mw_world::BlockDef::solid("base:stone", 1))
        .unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_glow_twins(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    mw_content::whole_machines::register_blocks(&mut reg).unwrap();
    reg
}

pub struct Rig {
    pub reg: Registry,
    pub world: World,
    pub state: FactoryState,
    pub containers: Containers,
}

impl Rig {
    pub fn new() -> Self {
        let reg = registry();
        let (items, recipes) = mw_content::plant_items_with(r#"{"items":[]}"#).unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 7, None).unwrap();
        let mut world = World::new();
        for cx in -1..=2 {
            for cz in -1..=2 {
                world.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
            }
        }
        let containers = Containers::new(&reg, 64);
        let mut rig = Self {
            reg,
            world,
            state,
            containers,
        };
        rig.flush();
        rig
    }

    pub fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state
            .on_events(&self.world, &events, &mut self.containers);
    }

    pub fn set(&mut self, pos: BlockPos, name: &str) {
        let id = self
            .reg
            .lookup(name)
            .unwrap_or_else(|| panic!("unknown block {name}"));
        self.world.set_block(pos, id);
    }

    pub fn build_sample(&mut self, layers: u32, with_optional_ports: bool) {
        self.set(CTRL, PROCESS_SAMPLE_CTRL);
        self.set(CTRL.offset([0, -1, 0]), "base:shell_t1");
        self.set(CTRL.offset([0, 0, -1]), "base:port_item_in");
        self.set(CTRL.offset([0, 0, 1]), "base:port_energy_t1");
        self.set(CTRL.offset([0, 0, 2]), "base:cable_t1");
        self.set(CTRL.offset([0, 0, 3]), "base:generator");
        for k in 1..=8 {
            let p = CTRL.offset([k, 0, 0]);
            if k <= layers as i32 {
                self.set(p, "base:shell_t1");
            } else if k == layers as i32 + 1 {
                self.set(p, "base:port_item_out");
            } else {
                self.set(p, "base:air");
            }
        }
        if with_optional_ports {
            self.set(CTRL.offset([-1, 0, 0]), "base:port_supply");
            self.set(CTRL.offset([0, 1, 0]), "base:port_fluid_in_t1");
            self.set(CTRL.offset([-1, 1, 0]), "base:port_fluid_in_t1");
            self.set(CTRL.offset([-1, -1, 0]), "base:port_fluid_out_t1");
        }
        self.flush();
        self.state
            .industry
            .add_fuel(CTRL.offset([0, 0, 3]), "coal", 10);
    }

    pub fn item_id(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    /// `base:press` 的 `iron_ingot` 同料可做齿轮或铁板，需像玩家一样先选 `gear` 配方。
    pub fn pick_gear(&mut self) {
        let gear = self.item_id("gear");
        let id = self
            .state
            .industry
            .shop
            .recipes_at(CTRL)
            .into_iter()
            .find(|r| r.outputs == [(gear, 1)])
            .expect("press gear recipe")
            .id;
        self.state
            .industry
            .with_machine(CTRL, |m| m.set_recipe_choice(Some(id)))
            .unwrap();
    }
}
