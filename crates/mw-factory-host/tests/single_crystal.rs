//! 单晶叶片四道工序在真机器上跑一遍：机器认得配方、档位够、流体装得下、产物拿得到。

mod reactor_layout;

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

fn at(x: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(4), coord(12))
}

impl Site {
    fn new() -> Self {
        let mut reg = Registry::new();
        mw_worldgen::palette::Palette::register(&mut reg).unwrap();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let endgame = mw_content::shard_items::ENDGAME_GROUPS;
        mw_content::shard_extra::register_extra_blocks(&mut reg, endgame).unwrap();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        for x in 0..=3 {
            world.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::filled(AIR));
        }
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    fn item(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    /// 放一台机器接上电，投料开工，直到产出 `out`。
    fn step(
        &mut self,
        x: i32,
        machine: &str,
        items: &[(&str, u32)],
        fluid: (&str, u32),
        out: &str,
    ) {
        self.put(at(x), machine);
        // 化工控制器要搭成三节反应炉：电从能量口接，产物从物品出口取。
        let reactor = machine.strip_prefix("chem_controller_t");
        let (source, take_from) = match reactor {
            Some(tier) => {
                for (offset, block) in reactor_layout::shell(tier.parse().unwrap()) {
                    self.put(at(x).offset(offset), &block);
                }
                self.put(at(x).offset([0, 0, 2]), "cable_t5");
                let source = at(x).offset([0, 0, 3]);
                self.put(source, "creative_source");
                let catalyst = self.item("catalyst");
                let supply = at(x).offset(reactor_layout::SUPPLY);
                let took = self
                    .state
                    .industry
                    .with_machine(supply, |m| m.input.insert(catalyst, 1));
                assert_eq!(took, Some(1));
                (source, at(x).offset(reactor_layout::ITEM_OUT))
            }
            None => {
                self.put(at(x + 1), "cable_t5");
                self.put(at(x + 2), "creative_source");
                (at(x + 2), at(x))
            }
        };
        let out = self.item(out);
        let rows = self.state.machine_window(at(x), 0).unwrap().recipes;
        let name = |r: &(String, u32)| self.item(&r.0);
        let recipe = (rows.iter())
            .find(|r| r.outputs.iter().any(|o| name(o) == out))
            .unwrap_or_else(|| panic!("{machine} 做不出这一步"))
            .id;
        let ind = &mut self.state.industry;
        ind.shop.set_recipe_choice(at(x), Some(recipe)).unwrap();
        for &(key, n) in items {
            let id = self.item(key);
            let took = self
                .state
                .industry
                .with_machine(at(x), |m| m.input.insert(id, n));
            assert_eq!(took, Some(n), "{machine} 收不下 {key}");
        }
        let id = self.state.industry.shop.fluid_id(fluid.0).unwrap();
        let filled = self
            .state
            .industry
            .with_machine(at(x), |m| m.tanks_in[0].write().unwrap().fill(id, fluid.1));
        assert_eq!(filled, Some(Ok(fluid.1)), "{machine} 装不下 {}", fluid.0);
        // 电源一下换一档，每档跑一分钟，做出来为止。
        for _ in 0..8 {
            assert!(self.state.industry.use_block(source));
            self.state.advance(60_000).unwrap();
            let made = self
                .state
                .industry
                .read_machine(take_from, |m| m.output.count(out));
            if made.unwrap() > 0 {
                return;
            }
        }
        let w = self.state.machine_window(at(x), 0).unwrap();
        panic!(
            "{machine} 没做出来：{:?} {} {:?}",
            w.state, w.reason, w.missing
        );
    }
}

#[test]
fn a_single_crystal_blade_runs_through_real_machines() {
    let mut s = Site::new();
    let cast = [("superalloy_ingot", 4), ("ceramic_shell", 1)];
    s.step(
        2,
        "foundry_controller_t6",
        &cast,
        ("water", 3000),
        "sx_cast",
    );
    s.step(
        10,
        "chem_controller_t5",
        &[("sx_cast", 1)],
        ("water", 500),
        "sx_stripped",
    );
    let blank = [("sx_stripped", 1)];
    s.step(
        18,
        "annealing_furnace",
        &blank,
        ("nitrogen", 1000),
        "sx_blank",
    );
    let coat = [("sx_blank", 4), ("bond_coat_powder", 4), ("alumina", 12)];
    s.step(
        26,
        "foundry_controller_t6",
        &coat,
        ("nitrogen", 4000),
        "turbine_blade_sx",
    );
}
