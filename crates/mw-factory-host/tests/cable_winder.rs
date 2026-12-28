//! 绕缆机：靠传动轴转，铜线和黄铜板进，电缆出；不接在轴上就不动。

use mw_factory_host::FactoryState;
use mw_world::{body, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const HOME: BlockPos = BlockPos::new(6, 4, 8);

struct Yard {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: mw_mod_logistics::site::Containers,
}

impl Yard {
    fn new() -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::whole_machines::register_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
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

    /// 放一格，`turn` 是朝向，再像宿主那样收拾占位格。
    fn put(&mut self, at: BlockPos, name: &str, turn: u32) {
        let id = self.reg.lookup(name).unwrap_or(AIR);
        let id = mw_world::BlockId(id.0 + turn);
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
}

/// 蒸汽机经 `link` 接到两格外的绕缆机，跑十秒后出了几根电缆。
fn wound(link: &str) -> u32 {
    let mut yard = Yard::new();
    let (engine, winder) = (HOME, HOME.offset([2, 0, 0]));
    yard.put(engine, "base:steam_engine_t1", 1);
    yard.put(HOME.offset([1, 0, 0]), link, 0);
    yard.put(winder, "base:cable_winder", 0);
    let industry = &mut yard.state.industry;
    let steam = industry.shop.fluid_id("steam").unwrap();
    let id = |key: &str| industry.items().id(key).unwrap().0;
    let (wire, brass, cable) = (id("wire"), id("plate_brass"), id("cable"));
    industry
        .with_machine(engine, |m| {
            m.tanks_in[0].write().unwrap().fill(steam, 2_000).unwrap();
        })
        .unwrap();
    industry
        .with_machine(winder, |m| {
            assert_eq!(m.input.insert(wire, 2), 2);
            assert_eq!(m.input.insert(brass, 1), 1);
        })
        .unwrap();
    for _ in 0..200 {
        yard.state.advance(50).unwrap();
    }
    let read = |m: &mut mw_machine::Machine| m.output.count(cable);
    yard.state.industry.with_machine(winder, read).unwrap()
}

#[test]
fn wire_and_brass_become_cable_on_a_shaft_and_not_beside_it() {
    assert_eq!(wound("base:drive_shaft:x"), 4);
    // 同样的摆法换成空着一格：没有轴就没有动力。
    assert_eq!(wound("base:air"), 0);
}
