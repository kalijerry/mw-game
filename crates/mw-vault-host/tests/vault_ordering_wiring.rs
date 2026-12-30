//! 库网宿主存取排序、并发抢占与守恒接线测试：排序无关性、满盘/缺料/非法载荷拒收、步长确定性与远坐标。

use mw_factory_host::FactoryState;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_vault::disk_for;
use mw_vault::media::Medium;
use mw_vault::terminal::{Sort, Tab, Terminal};
use mw_vault::vault::Stock;
use mw_vault_host::{written_card_with, OrderState, PatternDraft, VaultNet, VaultOp};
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
    term: BlockPos,
    port: BlockPos,
    oven: BlockPos,
}

impl Rig {
    fn at(base: BlockPos, disk_key: &str) -> Self {
        let p = |x, y, z| BlockPos::new(base.x + x, base.y + y, base.z + z);
        let (rack, line, term) = (p(0, 1, 1), p(1, 1, 1), p(2, 1, 1));
        let (port, oven) = (p(1, 1, 2), p(2, 1, 2));
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS
            .iter()
            .copied()
            .chain(["base:coke_oven"])
        {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        mw_vault::register_vault_blocks(&mut reg).unwrap();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (cat, cat_r) = mw_content::default_items().unwrap();
        let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(base.chunk(), Chunk::filled(AIR));
        world.drain_events();
        for (at, name) in [
            (rack, "base:vault_rack"),
            (line, "base:vault_line_light"),
            (term, "base:vault_term"),
            (port, "base:vault_port_feed"),
            (oven, "base:coke_oven"),
        ] {
            world.set_block(at, reg.lookup(name).unwrap());
        }
        let events = world.drain_events();
        let mut chests = mw_mod_logistics::site::Containers::new(&reg, 64);
        state.on_events(&world, &events, &mut chests);
        let mut net = VaultNet::new(&reg);
        net.apply(&world, &events, &events);
        net.racks()
            .insert(rack, 0, disk_for(disk_key).unwrap())
            .unwrap();
        Self {
            reg,
            world,
            state,
            items: cat,
            recipes: cat_r,
            net,
            term,
            port,
            oven,
        }
    }

    fn ids(&self, key: &str) -> (u32, u32) {
        (
            self.items.id(key).unwrap().0,
            self.state.industry.items().id(key).unwrap().0,
        )
    }

    fn op(&mut self, at: BlockPos, op: &VaultOp) -> bool {
        self.net.apply_op(at, op, &self.items, Some(&self.state))
    }

    fn put(&mut self, item: &str, qty: u32) -> bool {
        let item = item.to_owned();
        self.op(self.term, &VaultOp::Put { slot: 0, item, qty })
    }

    fn take(&mut self, item: &str, qty: u32) -> bool {
        let item = item.to_owned();
        self.op(self.term, &VaultOp::Take { item, qty })
    }

    fn card(&mut self, slot: usize, inp: u32, in_qty: u32, out: u32) {
        let draft = PatternDraft {
            processing: true,
            inputs: std::array::from_fn(|i| (i == 0).then_some((inp, in_qty))),
            outputs: std::array::from_fn(|i| (i == 0).then_some((out, 1))),
            ..PatternDraft::default()
        };
        let lookup = |name: &str| self.state.industry.shop.fluid_id(name);
        let stack = written_card_with(&self.items, &self.recipes, &draft, &lookup).unwrap();
        assert!(self
            .net
            .card_insert(self.port, slot, stack, &self.items, &self.world, &self.reg));
    }

    fn stock(&mut self, id: u32) -> u64 {
        self.net.stock(self.term).unwrap().total(Medium::Item, id)
    }

    fn sorted(&mut self, sort: Sort, descending: bool) -> Vec<(String, u64)> {
        let view = Terminal {
            tab: Tab::Items,
            search: String::new(),
            sort,
            descending,
            craftable_only: false,
        };
        let items = &self.items;
        let name = |_, k| items.resource_name(k).unwrap_or_default();
        self.net
            .entries(self.term, &view, &name)
            .unwrap()
            .into_iter()
            .map(|e| (name(Medium::Item, e.key), e.count))
            .collect()
    }

    fn tick(&mut self, steps: usize, dt_ms: u64) {
        for _ in 0..steps {
            let (s, w, i) = (&mut self.state, &self.world, &self.items);
            self.net.tick_orders(Some(s), w, i, dt_ms);
        }
    }

    fn views(&mut self) -> Vec<mw_vault_host::OrderView> {
        let (t, i, w, s) = (self.term, &self.items, &self.world, &mut self.state);
        self.net.orders_view(t, i, w, Some(s))
    }

    fn held(&self, f_item: u32) -> u32 {
        let read = |m: &mw_machine::Machine| m.input.count(f_item);
        self.state.industry.read_machine(self.oven, read).unwrap()
    }

    fn finish_oven(&mut self, out_item: u32) {
        self.state
            .industry
            .with_machine(self.oven, |m| {
                for (k, n) in m.input.items() {
                    m.input.extract(k, n);
                }
                m.output.insert(out_item, 1);
            })
            .unwrap();
    }
}

fn deposit_and_sort(base: BlockPos, reverse: bool) -> Vec<(String, u64)> {
    let mut r = Rig::at(base, "vault_disk_5");
    let mut batch = [("iron_ore", 12), ("copper_ingot", 30), ("iron_ingot", 5)];
    if reverse {
        batch.reverse();
    }
    for (key, qty) in batch {
        assert!(r.put(key, qty));
    }
    let asc = r.sorted(Sort::Name, false);
    assert_eq!(
        asc,
        r.sorted(Sort::Name, true)
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
    );
    let desc = r.sorted(Sort::Count, true);
    assert_eq!(
        desc.iter().map(|(_, n)| *n).collect::<Vec<_>>(),
        vec![30, 12, 5]
    );
    assert_eq!(
        r.sorted(Sort::Count, false),
        desc.iter().cloned().rev().collect::<Vec<_>>()
    );
    desc
}

#[test]
fn entries_sorting_and_deposit_order_are_deterministic() {
    let base = BlockPos::new(0, 0, 0);
    assert_eq!(deposit_and_sort(base, false), deposit_and_sort(base, true));
}

#[test]
fn rejects_full_disk_missing_material_and_invalid_payloads() {
    let mut r = Rig::at(BlockPos::new(0, 0, 0), "vault_disk_1");
    let cap = r.net.disk_use(r.term).cap;
    let ((iron, _), (copper, _)) = (r.ids("iron_ingot"), r.ids("copper_ingot"));
    let (plate, _) = r.ids("iron_plate");

    // 预填只留 5 件空位：超额存入整笔拒收并完全回滚。
    assert!(r.put("iron_ingot", u32::try_from(cap - 5).unwrap()));
    assert!(!r.put("copper_ingot", 6));
    assert_eq!((r.stock(iron), r.stock(copper)), (cap - 5, 0));

    // 多物品原子取料：缺第二种料时必须回滚第一种料，维持守恒。
    let items = vec![("iron_ingot".to_owned(), 4), ("copper_ingot".to_owned(), 1)];
    assert!(!r.op(r.term, &VaultOp::Draw { items }));
    assert_eq!((r.stock(iron), r.stock(copper)), (cap - 5, 0));

    // 缺料下单：plan_order 报告 !ready 且 start_order 拒收。
    r.card(0, iron, 2, plate);
    assert!(r.take("iron_ingot", u32::try_from(cap - 6).unwrap()));
    let (term, items, state) = (r.term, &r.items, Some(&r.state));
    let short = r.net.plan_order(term, plate, 1, items, state).unwrap();
    let row = short.rows.iter().find(|it| it.item == iron).unwrap();
    assert!(!short.ready && (row.used, row.missing) == (1, 1));
    assert!(!r.net.start_order(term, plate, 1, items, state));

    // 非法载荷与非终端/未加载位置一律拒收。
    assert!(!r.put("unknown_item_key", 1) && !r.take("unknown_item_key", 1));
    let item = "unknown_item_key".to_owned();
    let bad_order = VaultOp::OrderStart { item, qty: 1 };
    let bad_cancel = VaultOp::OrderCancel { id: 999 };
    assert!(!r.op(r.term, &bad_order) && !r.op(r.term, &bad_cancel));
    let unloaded = BlockPos::new(Coord::from(CHUNK_SIZE) * 4, 1, 1);
    assert!(!r.net.op_target(r.port, &bad_cancel) && !r.op(unloaded, &bad_cancel));
}

fn run_concurrent(base: BlockPos, steps: usize, dt_ms: u64) -> (OrderState, OrderState, [u64; 4]) {
    let mut r = Rig::at(base, "vault_disk_5");
    let ((iron, f_iron), (copper, f_copper)) = (r.ids("iron_ingot"), r.ids("copper_ingot"));
    let ((iron_p, f_iron_p), (copper_p, f_copper_p)) = (r.ids("iron_plate"), r.ids("copper_plate"));
    r.card(0, iron, 2, iron_p);
    r.card(1, copper, 3, copper_p);
    assert!(r.net.set_feed_blocking(r.port, true, &r.world, &r.reg));
    assert!(r.put("iron_ingot", 2) && r.put("copper_ingot", 3));
    assert!(r
        .net
        .start_order(r.term, iron_p, 1, &r.items, Some(&r.state)));
    assert!(r
        .net
        .start_order(r.term, copper_p, 1, &r.items, Some(&r.state)));
    r.tick(steps, dt_ms);

    // 先单持机 Running，次单停在 MachineBusy，禁止抢占或混料。
    assert_eq!((r.held(f_iron), r.held(f_copper)), (2, 0));
    let v1 = r.views();
    assert!(v1
        .iter()
        .any(|v| v.item == iron_p && v.state == OrderState::Running));
    assert!(v1
        .iter()
        .any(|v| v.item == copper_p && v.state == OrderState::MachineBusy));

    // 先单出货释放后，次单自动接管并完成，全程守恒。
    r.finish_oven(f_iron_p);
    r.tick(steps, dt_ms);
    assert_eq!((r.held(f_copper), r.held(f_iron)), (3, 0));
    r.finish_oven(f_copper_p);
    r.tick(steps, dt_ms);
    let v2 = r.views();
    let st = |item| v2.iter().find(|v| v.item == item).unwrap().state;
    let totals = [
        r.stock(iron_p),
        r.stock(copper_p),
        r.stock(iron),
        r.stock(copper),
    ];
    (st(iron_p), st(copper_p), totals)
}

#[test]
fn concurrent_orders_are_step_deterministic_and_conserve_at_far_64bit_coords() {
    let origin = BlockPos::new(0, 0, 0);
    let coarse = run_concurrent(origin, 4, 100);
    let fine = run_concurrent(origin, 8, 50);
    assert_eq!(coarse, (OrderState::Done, OrderState::Done, [1, 1, 0, 0]));
    assert_eq!(coarse, fine);

    let chunk = Coord::from(CHUNK_SIZE);
    let edge = Coord::try_from(HORIZONTAL_LIMIT).unwrap() / chunk * chunk - 64;
    for far in [BlockPos::new(edge, 0, -edge), BlockPos::new(-edge, 0, edge)] {
        assert_eq!(run_concurrent(far, 4, 100), coarse, "{far:?}");
        assert_eq!(
            deposit_and_sort(far, false),
            deposit_and_sort(origin, false),
            "{far:?}"
        );
    }
}
