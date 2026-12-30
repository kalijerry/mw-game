//! 库网宿主成批机器端口接线测试：配额与背压阻塞恢复、非法端口与非成批拒收、步长无关确定性、远端 64 位坐标。

use mw_factory_host::FactoryState;
use mw_items::{ItemId, ItemRegistry};
use mw_mod_vault::disk_for;
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_vault_host::{PortUse, VaultNet, PORT_PERIOD_MS};
use mw_world::{
    BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR, CHUNK_SIZE, HORIZONTAL_LIMIT,
};

const EXPORT: BlockPos = BlockPos::new(7, 4, 8);
const PRESS: BlockPos = BlockPos::new(8, 4, 8);
const IMPORT: BlockPos = BlockPos::new(9, 4, 8);
const DRILL: BlockPos = BlockPos::new(10, 4, 8);
const OVEN: BlockPos = BlockPos::new(9, 4, 9);
const RACK: BlockPos = BlockPos::new(7, 6, 8);
const LINE: [BlockPos; 3] = [
    BlockPos::new(7, 5, 8),
    BlockPos::new(8, 5, 8),
    BlockPos::new(9, 5, 8),
];

struct Rig {
    base: BlockPos,
    reg: Registry,
    world: World,
    state: FactoryState,
    catalog: ItemRegistry,
    net: VaultNet,
}

impl Rig {
    fn at(base: BlockPos) -> Self {
        let mut reg = Registry::new();
        mw_worldgen::palette::Palette::register(&mut reg).unwrap();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        reg.register(mw_world::BlockDef::solid("base:coke_oven", 0))
            .unwrap();
        mw_vault::register_vault_blocks(&mut reg).unwrap();
        mw_content::shard_extra::register_extra_blocks(
            &mut reg,
            mw_content::shard_items::ENDGAME_GROUPS,
        )
        .unwrap();
        let (items, recipes) = mw_content::endgame_items().unwrap();
        let catalog = mw_content::endgame_items().unwrap().0;
        let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();

        let mut world = World::new();
        let chunk = Coord::from(CHUNK_SIZE);
        for x in -1..2 {
            for z in 0..2 {
                let near = BlockPos::new(base.x + x * chunk, base.y, base.z + z * chunk);
                world.insert_chunk(near.chunk(), Chunk::filled(AIR));
            }
        }
        world.drain_events();
        let at = |p: BlockPos| BlockPos::new(base.x + p.x, base.y + p.y, base.z + p.z);
        for (pos, name) in [
            (PRESS, "base:dense_compressor"),
            (EXPORT, "base:vault_port_out"),
            (IMPORT, "base:vault_port_in"),
            (DRILL, "base:bulk_drill_t1"),
            (OVEN, "base:coke_oven"),
            (RACK, "base:vault_rack"),
            (LINE[0], "base:vault_line_light"),
            (LINE[1], "base:vault_line_light"),
            (LINE[2], "base:vault_line_light"),
        ] {
            world.set_block(at(pos), reg.lookup(name).unwrap());
        }
        let events = world.drain_events();
        let mut chests = mw_mod_logistics::site::Containers::new(&reg, 64);
        state.on_events(&world, &events, &mut chests);
        let mut net = VaultNet::new(&reg);
        net.apply(&world, &events, &events);
        Self {
            base,
            reg,
            world,
            state,
            catalog,
            net,
        }
    }

    fn p(&self, rel: BlockPos) -> BlockPos {
        let b = self.base;
        BlockPos::new(b.x + rel.x, b.y + rel.y, b.z + rel.z)
    }

    fn item(&self, key: &str) -> ItemId {
        self.state.industry.items().id(key).unwrap()
    }

    fn insert_disk(&mut self, slot: usize, key: &str) -> u64 {
        let disk = disk_for(key).unwrap();
        let cap = disk.limits.total;
        let rack = self.p(RACK);
        self.net.racks().insert(rack, slot, disk).unwrap();
        cap
    }

    fn tick(&mut self, steps: usize, dt_ms: u64) {
        for _ in 0..steps {
            let net = &mut self.net;
            net.tick_orders(Some(&mut self.state), &self.world, &self.catalog, dt_ms);
        }
    }

    fn stock_of(&mut self, item: ItemId) -> u64 {
        let p = self.p(IMPORT);
        self.net.stock(p).unwrap().total(Medium::Item, item.0)
    }

    fn vault_put(&mut self, item: ItemId, qty: u64) -> u64 {
        let p = self.p(IMPORT);
        let mut s = self.net.stock(p).unwrap();
        s.insert(Medium::Item, item.0, qty).rest
    }

    fn put_out(&mut self, rel: BlockPos, item: ItemId, qty: u32) {
        let pos = self.p(rel);
        let f = &mut self.state.industry.shop.factory;
        let id = f.machines.machine_at(pos).unwrap();
        f.plant.machine_mut(id).output.insert(item.0, qty);
    }

    fn m_out(&self, rel: BlockPos, item: ItemId) -> u32 {
        let f = &self.state.industry.shop.factory;
        let id = f.machines.machine_at(self.p(rel)).unwrap();
        f.plant.machine(id).output.count(item.0)
    }

    fn m_in(&self, rel: BlockPos, item: ItemId) -> u32 {
        let f = &self.state.industry.shop.factory;
        let id = f.machines.machine_at(self.p(rel)).unwrap();
        f.plant.machine(id).input.count(item.0)
    }

    fn use_export(&mut self, item: Option<ItemId>) -> PortUse {
        self.net
            .use_port(self.p(EXPORT), "base:vault_port_out", item)
    }
}

#[test]
fn rejects_invalid_ports_non_bulk_machines_and_resets_after_replace() {
    let mut r = Rig::at(BlockPos::new(0, 0, 0));
    r.insert_disk(0, "vault_disk_5");
    let (ore, ingot) = (r.item("iron_ore"), r.item("iron_ingot"));

    for (pos, name) in [
        (r.p(RACK), "base:vault_rack"),
        (r.p(LINE[0]), "base:vault_line_light"),
        (r.p(DRILL), "base:bulk_drill_t1"),
        (r.p(BlockPos::new(0, 4, 0)), "base:air"),
    ] {
        assert_eq!(r.net.use_port(pos, name, Some(ingot)), PortUse::Nothing);
    }
    let imp = r.net.use_port(r.p(IMPORT), "base:vault_port_in", None);
    assert_eq!(imp, PortUse::Import);
    assert_eq!(r.use_export(None), PortUse::Shows(None));
    assert_eq!(r.use_export(Some(ingot)), PortUse::Set(ingot));
    assert_eq!(r.use_export(None), PortUse::Shows(Some(ingot)));
    assert_eq!(r.use_export(Some(ingot)), PortUse::Cleared);
    assert_eq!(r.use_export(None), PortUse::Shows(None));

    // 导出口未指定时不喂料；非成批机器（bulk <= 1）不被成批导入口抽空。
    assert_eq!(r.vault_put(ingot, 500), 0);
    r.put_out(OVEN, ore, 40);
    r.tick(2, PORT_PERIOD_MS);
    assert_eq!((r.m_in(PRESS, ingot), r.m_out(OVEN, ore)), (0, 40));
    assert_eq!(r.stock_of(ore), 0);

    // 拆换导出口后过滤器必须清空且不继续喂料。
    assert_eq!(r.use_export(Some(ingot)), PortUse::Set(ingot));
    let export_id = r.reg.lookup("base:vault_port_out").unwrap();
    for block in [AIR, export_id] {
        r.world.set_block(r.p(EXPORT), block);
        let events = r.world.drain_events();
        r.net.apply(&r.world, &events, &events);
    }
    assert_eq!(r.use_export(None), PortUse::Shows(None));
    r.tick(2, PORT_PERIOD_MS);
    assert_eq!((r.m_in(PRESS, ingot), r.stock_of(ingot)), (0, 500));
}

#[test]
fn rejects_item_overflow_on_fluid_only_rack() {
    let mut r = Rig::at(BlockPos::new(0, 0, 0));
    r.insert_disk(0, "vault_disk_fluid_4");
    let ore = r.item("iron_ore");
    r.put_out(DRILL, ore, 250);
    r.tick(3, PORT_PERIOD_MS);
    assert_eq!((r.stock_of(ore), r.m_out(DRILL, ore)), (0, 250));
}

fn run_backpressure_and_quota(base: BlockPos) -> (u64, u32, u64, u32) {
    let mut r = Rig::at(base);
    let cap = r.insert_disk(0, "vault_disk_1");
    let (ore, ingot, copper) = (
        r.item("iron_ore"),
        r.item("iron_ingot"),
        r.item("copper_ingot"),
    );

    // 预填只留 100 件空位，钻机出料 350 件：首拍背压只收 100，余 250 留在机器。
    assert_eq!(r.vault_put(copper, cap - 100), 0);
    r.put_out(DRILL, ore, 350);
    r.tick(1, PORT_PERIOD_MS);
    assert_eq!((r.stock_of(ore), r.m_out(DRILL, ore)), (100, 250));
    // 满盘持续阻塞：再推进不丢不重。
    r.tick(2, PORT_PERIOD_MS);
    assert_eq!((r.stock_of(ore), r.m_out(DRILL, ore)), (100, 250));

    // 扩容并投放限量锭，导出口按库存配额补料且背压恢复后全部收完。
    r.insert_disk(1, "vault_disk_7");
    assert_eq!(r.vault_put(ingot, 120), 0);
    assert_eq!(r.use_export(Some(ingot)), PortUse::Set(ingot));
    r.tick(1, PORT_PERIOD_MS);
    assert_eq!((r.stock_of(ore), r.m_out(DRILL, ore)), (350, 0));
    assert_eq!((r.stock_of(ingot), r.m_in(PRESS, ingot)), (0, 120));
    assert_eq!(r.vault_put(ingot, 300), 0);
    r.tick(1, PORT_PERIOD_MS);
    (
        r.stock_of(ore),
        r.m_out(DRILL, ore),
        r.stock_of(ingot),
        r.m_in(PRESS, ingot),
    )
}

#[test]
fn backpressure_partial_drain_and_quota_recovery_conserve_items() {
    let got = run_backpressure_and_quota(BlockPos::new(0, 0, 0));
    assert_eq!(got, (350, 0, 0, 420));
}

#[test]
fn step_size_and_sub_beat_timing_are_deterministic() {
    let run = |steps: usize, dt_ms: u64| {
        let mut r = Rig::at(BlockPos::new(0, 0, 0));
        r.insert_disk(0, "vault_disk_5");
        let (ore, ingot) = (r.item("iron_ore"), r.item("iron_ingot"));
        r.put_out(DRILL, ore, 600);
        assert_eq!(r.vault_put(ingot, 250), 0);
        assert_eq!(r.use_export(Some(ingot)), PortUse::Set(ingot));
        r.tick(steps, dt_ms);
        (
            r.stock_of(ore),
            r.m_out(DRILL, ore),
            r.stock_of(ingot),
            r.m_in(PRESS, ingot),
        )
    };
    let mut sub = Rig::at(BlockPos::new(0, 0, 0));
    sub.insert_disk(0, "vault_disk_5");
    let ore = sub.item("iron_ore");
    sub.put_out(DRILL, ore, 100);
    sub.tick(1, PORT_PERIOD_MS - 1);
    assert_eq!((sub.stock_of(ore), sub.m_out(DRILL, ore)), (0, 100));
    sub.tick(1, 1);
    assert_eq!((sub.stock_of(ore), sub.m_out(DRILL, ore)), (100, 0));

    let coarse = run(2, PORT_PERIOD_MS * 2);
    let fine = run(20, PORT_PERIOD_MS / 5);
    assert_eq!(coarse, (600, 0, 0, 250));
    assert_eq!(coarse, fine);
}

#[test]
fn works_identically_at_far_64bit_world_coordinates() {
    let chunk = Coord::from(CHUNK_SIZE);
    let edge = Coord::try_from(HORIZONTAL_LIMIT).unwrap() / chunk * chunk - 64;
    let origin = run_backpressure_and_quota(BlockPos::new(0, 0, 0));
    for base in [BlockPos::new(edge, 0, -edge), BlockPos::new(-edge, 0, edge)] {
        assert_eq!(run_backpressure_and_quota(base), origin, "{base:?}");
    }
}
