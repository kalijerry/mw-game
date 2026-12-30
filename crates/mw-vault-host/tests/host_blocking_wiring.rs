//! 宿主层供料口阻塞模式集成测试：边界校验、并发隔离、缺料诊断与确定性恢复、远端 64 位坐标。

use mw_factory_host::FactoryState;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_vault::disk_for;
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_vault_host::{written_card_with, OrderState, PatternDraft, VaultNet};
use mw_world::{
    BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR, CHUNK_SIZE, HORIZONTAL_LIMIT,
};

struct Rig {
    reg: Registry,
    world: World,
    state: FactoryState,
    items: ItemRegistry,
    recipes: RecipeRegistry,
    net: VaultNet,
    rack: BlockPos,
    term: BlockPos,
    port: BlockPos,
    m1: BlockPos,
    m2: BlockPos,
}

impl Rig {
    fn at(base: BlockPos) -> Self {
        let p = |x: Coord, y: Coord, z: Coord| BlockPos::new(base.x + x, base.y + y, base.z + z);
        let (rack, line, term) = (p(0, 1, 1), p(1, 1, 1), p(2, 1, 1));
        let (port, m1, m2) = (p(1, 1, 2), p(2, 1, 2), p(0, 1, 2));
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
        world.insert_chunk(base.chunk(), Chunk::filled(AIR));
        world.drain_events();
        for (at, name) in [
            (rack, "base:vault_rack"),
            (line, "base:vault_line_light"),
            (term, "base:vault_term"),
            (port, "base:vault_port_feed"),
            (m1, "base:coke_oven"),
            (m2, "base:coke_oven"),
        ] {
            world.set_block(at, reg.lookup(name).unwrap());
        }
        let events = world.drain_events();
        let mut chests = mw_mod_logistics::site::Containers::new(&reg, 64);
        state.on_events(&world, &events, &mut chests);
        let mut net = VaultNet::new(&reg);
        net.apply(&world, &events, &events);
        for (slot, key) in [(0, "vault_disk_5"), (1, "vault_disk_fluid_4")] {
            net.racks()
                .insert(rack, slot, disk_for(key).unwrap())
                .unwrap();
        }
        Self {
            reg,
            world,
            state,
            items: catalog,
            recipes: catalog_recipes,
            net,
            rack,
            term,
            port,
            m1,
            m2,
        }
    }

    fn ids(&self, key: &str) -> (u32, u32) {
        (
            self.items.id(key).unwrap().0,
            self.state.industry.items().id(key).unwrap().0,
        )
    }

    fn card(&mut self, slot: usize, inp: u32, in_qty: u32, out: u32, fluid: Option<(&str, u32)>) {
        let draft = PatternDraft {
            processing: true,
            inputs: std::array::from_fn(|i| (i == 0).then_some((inp, in_qty))),
            outputs: std::array::from_fn(|i| (i == 0).then_some((out, 1))),
            fluid_inputs: fluid.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
            ..PatternDraft::default()
        };
        let lookup = |name: &str| self.state.industry.shop.fluid_id(name);
        let stack = written_card_with(&self.items, &self.recipes, &draft, &lookup).unwrap();
        assert!(self
            .net
            .card_insert(self.port, slot, stack, &self.items, &self.world, &self.reg));
    }

    fn put(&mut self, m: Medium, id: u32, qty: u64) {
        assert_eq!(
            self.net.stock(self.term).unwrap().insert(m, id, qty).rest,
            0
        );
    }

    fn start(&mut self, out: u32, qty: u64) -> bool {
        self.net
            .start_order(self.term, out, qty, &self.items, Some(&self.state))
    }

    fn tick(&mut self, steps: usize, dt_ms: u64) {
        for _ in 0..steps {
            self.net
                .tick_orders(Some(&mut self.state), &self.world, &self.items, dt_ms);
        }
    }

    fn views(&mut self) -> Vec<mw_vault_host::OrderView> {
        self.net
            .orders_view(self.term, &self.items, &self.world, Some(&mut self.state))
    }

    fn held(&self, pos: BlockPos, f_item: u32) -> (u32, u32) {
        self.state
            .industry
            .read_machine(pos, |m| {
                let fluid = m.tanks_in.iter().map(|t| t.read().unwrap().amount()).sum();
                (m.input.count(f_item), fluid)
            })
            .unwrap()
    }

    fn clear_in(&mut self, pos: BlockPos, out: Option<u32>) {
        self.state
            .industry
            .with_machine(pos, |m| {
                for (k, n) in m.input.items() {
                    m.input.extract(k, n);
                }
                for tank in &m.tanks_in {
                    tank.write().unwrap().drain(u32::MAX);
                }
                if let Some(id) = out {
                    m.output.insert(id, 1);
                }
            })
            .unwrap();
    }

    fn occupy_both(&mut self, f_item: u32) {
        for pos in [self.m1, self.m2] {
            self.state
                .industry
                .with_machine(pos, |m| m.input.insert(f_item, 1))
                .unwrap();
        }
    }
}

#[test]
fn set_feed_blocking_validates_target_and_resets_after_block_replace() {
    let mut r = Rig::at(BlockPos::new(0, 0, 0));
    let unloaded = BlockPos::new(Coord::from(CHUNK_SIZE) * 4, 1, 2);
    for bad in [r.term, r.rack, r.m1, unloaded] {
        assert!(!r.net.set_feed_blocking(bad, true, &r.world, &r.reg));
    }
    assert!(r.net.set_feed_blocking(r.port, true, &r.world, &r.reg));

    // 拆除再放回同位置供料口，阻塞开关必须回到默认关闭状态。
    let ((iron, f_iron), (plate, _)) = (r.ids("iron_ingot"), r.ids("iron_plate"));
    let feed = r.reg.lookup("base:vault_port_feed").unwrap();
    for block in [AIR, feed] {
        r.world.set_block(r.port, block);
        let events = r.world.drain_events();
        r.net.apply(&r.world, &events, &events);
    }
    r.card(0, iron, 2, plate, None);
    r.occupy_both(f_iron);
    r.put(Medium::Item, iron, 2);
    assert!(r.start(plate, 1));
    r.tick(4, 100);
    assert_eq!(r.held(r.m1, f_iron).0 + r.held(r.m2, f_iron).0, 4);
}

#[test]
fn concurrent_orders_stay_isolated_across_machines_under_blocking() {
    let mut r = Rig::at(BlockPos::new(0, 0, 0));
    let ((iron, f_iron), (copper, f_copper)) = (r.ids("iron_ingot"), r.ids("copper_ingot"));
    let ((iron_p, f_iron_p), (copper_p, f_copper_p)) = (r.ids("iron_plate"), r.ids("copper_plate"));
    let water = r.state.industry.shop.fluid_id("water").unwrap();

    r.card(0, iron, 2, iron_p, Some(("water", 250)));
    r.card(1, copper, 3, copper_p, None);
    assert!(r.net.set_feed_blocking(r.port, true, &r.world, &r.reg));
    r.put(Medium::Item, iron, 2);
    r.put(Medium::Fluid, water, 250);
    r.put(Medium::Item, copper, 3);
    assert!(r.start(iron_p, 1) && r.start(copper_p, 1));
    r.tick(10, 100);

    // 首单占用机器并进入 Running，次单受阻塞保护停在 MachineBusy 且绝不混料。
    let pos = [r.m1, r.m2]
        .into_iter()
        .find(|&p| r.held(p, f_iron).0 > 0)
        .unwrap();
    assert_eq!(
        (r.held(pos, f_iron), r.held(pos, f_copper).0),
        ((2, 250), 0)
    );
    let v1 = r.views();
    assert!(v1
        .iter()
        .any(|v| v.item == iron_p && v.state == OrderState::Running));
    assert!(v1
        .iter()
        .any(|v| v.item == copper_p && v.state == OrderState::MachineBusy));

    // 首单出货释放机器后，次单自动推进到干净机器且不串入铁/水。
    r.clear_in(pos, Some(f_iron_p));
    r.tick(4, 100);
    assert_eq!((r.held(pos, f_copper), r.held(pos, f_iron).0), ((3, 0), 0));
    r.clear_in(pos, Some(f_copper_p));
    r.tick(4, 100);
    let s = r.net.stock(r.term).unwrap();
    let totals = (
        s.total(Medium::Item, iron_p),
        s.total(Medium::Item, copper_p),
        s.total(Medium::Item, iron),
        s.total(Medium::Item, copper),
        s.total(Medium::Fluid, water),
    );
    assert_eq!(totals, (1, 1, 0, 0, 0));
}

#[test]
fn shortage_diagnostics_and_deterministic_resume_across_step_sizes() {
    let run = |steps: usize, dt_ms: u64| {
        let mut r = Rig::at(BlockPos::new(0, 0, 0));
        let ((iron, f_iron), (plate, f_plate)) = (r.ids("iron_ingot"), r.ids("iron_plate"));
        let water = r.state.industry.shop.fluid_id("water").unwrap();
        r.card(0, iron, 2, plate, Some(("water", 200)));
        assert!(r.net.set_feed_blocking(r.port, true, &r.world, &r.reg));

        r.put(Medium::Item, iron, 1);
        let short = r
            .net
            .plan_order(r.term, plate, 1, &r.items, Some(&r.state))
            .unwrap();
        let row = short.rows.iter().find(|it| it.item == iron).unwrap();
        assert!(!short.ready && (row.used, row.missing) == (1, 1) && !r.start(plate, 1));

        r.put(Medium::Item, iron, 1);
        r.put(Medium::Fluid, water, 200);
        r.occupy_both(f_iron);
        assert!(r.start(plate, 1));
        r.tick(steps, dt_ms);
        assert!(matches!(r.views()[0].state, OrderState::MachineBusy));

        r.clear_in(r.m1, None);
        r.tick(steps, dt_ms);
        assert_eq!(r.held(r.m1, f_iron), (2, 200));
        r.clear_in(r.m1, Some(f_plate));
        r.tick(steps, dt_ms);
        let out = r.net.stock(r.term).unwrap().total(Medium::Item, plate);
        (r.views()[0].state, out, r.held(r.m2, f_iron).0)
    };
    let (coarse, fine) = (run(4, 100), run(8, 50));
    assert_eq!(coarse, (OrderState::Done, 1, 1));
    assert_eq!(coarse, fine);
}

#[test]
fn blocking_mode_works_at_far_64bit_world_coordinates() {
    let chunk = Coord::from(CHUNK_SIZE);
    let edge = Coord::try_from(HORIZONTAL_LIMIT).unwrap() / chunk * chunk - 64;
    for x in [edge, -edge] {
        let mut r = Rig::at(BlockPos::new(x, 0, -x));
        let ((iron, f_iron), (plate, _)) = (r.ids("iron_ingot"), r.ids("iron_plate"));
        let water = r.state.industry.shop.fluid_id("water").unwrap();
        r.card(0, iron, 2, plate, Some(("water", 200)));
        assert!(r.net.set_feed_blocking(r.port, true, &r.world, &r.reg));
        r.occupy_both(f_iron);
        r.put(Medium::Item, iron, 2);
        r.put(Medium::Fluid, water, 200);
        assert!(r.start(plate, 1));
        r.tick(4, 100);
        assert!(matches!(r.views()[0].state, OrderState::MachineBusy));
        r.clear_in(r.m1, None);
        r.tick(4, 100);
        assert_eq!(
            (r.held(r.m1, f_iron), r.held(r.m2, f_iron).0),
            ((2, 200), 1)
        );
    }
}
