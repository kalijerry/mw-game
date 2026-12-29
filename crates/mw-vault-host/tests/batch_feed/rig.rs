//! 集成测试夹具：一条带盘架、终端、供料口与两台焦炉的库网实验台。

use mw_factory_host::FactoryState;
use mw_items::ItemRegistry;
use mw_mod_vault::disk_for;
use mw_vault_host::VaultNet;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

pub(crate) const RACK: BlockPos = BlockPos::new(0, 1, 1);
pub(crate) const LINE: BlockPos = BlockPos::new(1, 1, 1);
pub(crate) const TERM: BlockPos = BlockPos::new(2, 1, 1);
pub(crate) const PORT: BlockPos = BlockPos::new(1, 1, 2);
pub(crate) const M1: BlockPos = BlockPos::new(2, 1, 2);
pub(crate) const M2: BlockPos = BlockPos::new(0, 1, 2);

pub(crate) struct Rig {
    pub reg: Registry,
    pub world: World,
    pub state: FactoryState,
    pub items: ItemRegistry,
    pub recipes: mw_items::RecipeRegistry,
    pub net: VaultNet,
}

pub(crate) fn setup() -> Rig {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    reg.register(mw_world::BlockDef::solid("base:coke_oven", 0))
        .unwrap();
    mw_vault::register_vault_blocks(&mut reg).unwrap();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (catalog, catalog_recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();

    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    for (pos, name) in [
        (RACK, "base:vault_rack"),
        (LINE, "base:vault_line_light"),
        (TERM, "base:vault_term"),
        (PORT, "base:vault_port_feed"),
        (M1, "base:coke_oven"),
        (M2, "base:coke_oven"),
    ] {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    let mut chests = mw_mod_logistics::site::Containers::new(&reg, 64);
    state.on_events(&world, &events, &mut chests);

    let mut net = VaultNet::new(&reg);
    net.apply(&world, &events, &events);
    net.racks()
        .insert(RACK, 0, disk_for("vault_disk_5").unwrap())
        .unwrap();
    net.racks()
        .insert(RACK, 1, disk_for("vault_disk_fluid_4").unwrap())
        .unwrap();
    Rig {
        reg,
        world,
        state,
        items: catalog,
        recipes: catalog_recipes,
        net,
    }
}
