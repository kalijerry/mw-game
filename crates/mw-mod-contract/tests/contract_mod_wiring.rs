//! 模组层工程合同接线集成测试：委托与奖励联动、存档往返与坏载荷拒收、步长确定性与远坐标隔离。

use std::collections::BTreeMap;

use mw_contract::BATCH_MS;
use mw_mod_contract::{
    Book, ContractSite, Depot, OfficeState, Pos, SiteState, Stock, BENCH_POWER, BENCH_REACH,
    DESK_POWER, WATER_REACH,
};
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const BOOK_JSON: &str = r#"{"contracts":[
 {"id":"small","kind":"small","phases":[{"lots":[{"id":"a","specs":[{"id":"x","items":{"rod":4}}]}],"reward":{"ore":8}}]},
 {"id":"large","kind":"large","requires":["small"],"phases":[{"lots":[
   {"id":"a","specs":[{"id":"heavy","items":{"plate":32}},{"id":"light","items":{"alloy":16}}]},
   {"id":"b","specs":[{"id":"x","items":{"gear":8}}],"swap":{"ingot":24}}],"reward":{"crane":1}}]},
 {"id":"bridge","kind":"project","requires":["small"],"site":{"distance":32,"water":true,"crate_item":"crate"},
  "phases":[{"lots":[{"id":"a","specs":[{"id":"x","items":{"rod":2}}]}],"crates":2,
     "build":[{"from":[0,0,1],"to":[0,0,2],"block":"base:concrete"}],"reward":{"ore":3}}]}
]}"#;

const NAMES: [&str; 3] = ["contract_desk", "contract_bench", "contract_site"];

#[derive(Default)]
struct MemoryDepot {
    input: BTreeMap<Pos, Stock>,
    output: BTreeMap<Pos, Stock>,
}

impl Depot for MemoryDepot {
    fn peek(&mut self, desk: Pos) -> Stock {
        self.input.get(&desk).cloned().unwrap_or_default()
    }
    fn take(&mut self, desk: Pos, item: &str, n: u64) -> u64 {
        let have = self.input.entry(desk).or_default();
        let Some(slot) = have.get_mut(item) else {
            return 0;
        };
        let got = n.min(*slot);
        *slot -= got;
        if *slot == 0 {
            have.remove(item);
        }
        got
    }
    fn give(&mut self, desk: Pos, item: &str, n: u64) -> u64 {
        *self
            .output
            .entry(desk)
            .or_default()
            .entry(item.into())
            .or_default() += n;
        n
    }
}

impl MemoryDepot {
    fn put(&mut self, p: BlockPos, item: &str, n: u64) {
        let slot = self.input.entry([p.x, p.y, p.z]).or_default();
        *slot.entry(item.into()).or_default() += n;
    }
    fn got(&self, p: BlockPos, item: &str) -> u64 {
        let out = self.output.get(&[p.x, p.y, p.z]);
        out.and_then(|s| s.get(item)).copied().unwrap_or(0)
    }
}

fn build_registry() -> (Registry, [BlockId; 4]) {
    let mut reg = Registry::new();
    let mut add = |n| reg.register(BlockDef::solid(n, 0)).unwrap();
    let ids = [
        add("base:contract_desk"),
        add("base:contract_bench"),
        add("base:contract_site"),
        add("base:water"),
    ];
    (reg, ids)
}

fn new_site(reg: &dyn BlockRegistry) -> ContractSite {
    let book = Book::parse(&[BOOK_JSON]).unwrap();
    ContractSite::new(book, reg, NAMES)
}

fn flush(site: &mut ContractSite, world: &mut World) -> Vec<(BlockPos, Stock)> {
    let events = world.drain_events();
    site.apply(world, &events)
}

fn place(world: &mut World, pos: BlockPos, id: BlockId) {
    let c = pos.chunk();
    if !world.is_loaded(c) {
        world.insert_chunk(c, Chunk::filled(AIR));
    }
    world.set_block(pos, id);
}

#[test]
fn wiring_order_delivery_rewards_buttons_and_milestones() {
    let (reg, [desk_id, bench_id, site_id, water_id]) = build_registry();
    let mut site = new_site(&reg);
    let mut world = World::new();
    let mut depot = MemoryDepot::default();

    let desk = BlockPos::new(0, 0, 0);
    let near_bench = BlockPos::new(i64::from(BENCH_REACH), 0, 0);
    let far_bench = BlockPos::new(i64::from(BENCH_REACH) + 1, 0, 0);
    let dry_site = BlockPos::new(0, 0, 40);
    let wet_site = BlockPos::new(40, 0, 0);
    let water_pos = wet_site.offset([WATER_REACH, -1, 0]);

    for (pos, id) in [
        (desk, desk_id),
        (near_bench, bench_id),
        (far_bench, bench_id),
        (dry_site, site_id),
        (water_pos, water_id),
        (wet_site, site_id),
    ] {
        place(&mut world, pos, id);
    }
    let events = world.drain_events();
    assert!(site.apply(&world, &events).is_empty());

    let demands: BTreeMap<BlockPos, u64> = site.demands().into_iter().collect();
    assert_eq!(demands.get(&desk), Some(&(DESK_POWER + BENCH_POWER)));
    assert_eq!(demands.get(&dry_site), Some(&DESK_POWER));
    assert_eq!(demands.get(&wet_site), Some(&DESK_POWER));

    assert!(site.pressable(desk, "contract_take:small"));
    assert!(site.pressable(desk, "contract_next"));
    assert!(!site.pressable(desk, "contract_unknown"));
    assert!(!site.pressable(dry_site, "contract_take:small"));

    site.set_power(desk, true);
    site.set_power(dry_site, true);
    site.set_power(wet_site, true);
    assert!(site.press(desk, "contract_take:small"));
    assert!(!site.press(desk, "contract_ride"));
    depot.put(desk, "rod", 4);
    site.advance(BATCH_MS + 100, &mut depot);
    assert_eq!(depot.got(desk, "ore"), 8);
    let ms = site.take_milestones();
    assert!(ms.contains(&"signed".to_string()));
    assert!(ms.contains(&"batch".to_string()));
    assert!(ms.contains(&"done:small".to_string()));

    assert!(site.press(desk, "contract_take:bridge"));
    depot.put(desk, "rod", 2);
    site.advance(BATCH_MS + 100, &mut depot);
    assert_eq!(depot.got(desk, "crate"), 2);
    assert_eq!(site.office_view(desk).unwrap().state, OfficeState::Shipping);
    assert_eq!(site.site_view(dry_site).unwrap().state, SiteState::Waiting);
    assert_eq!(
        site.site_view(wet_site).unwrap().state,
        SiteState::Receiving
    );

    depot.put(wet_site, "crate", 2);
    site.advance(100, &mut depot);
    let built: Vec<BlockPos> = site.builds().map(|(p, _)| p).collect();
    assert!(!built.is_empty());
    assert_eq!(depot.got(wet_site, "ore"), 3);
    site.built(&built);
    assert_eq!(site.builds().count(), 0);
    assert!(site.take_milestones().contains(&"done:bridge".to_string()));

    // 拆除带有在途货物的合同台会退回掉落库存。
    assert!(site.press(desk, "contract_take:large"));
    depot.put(desk, "plate", 10);
    site.advance(100, &mut depot);
    let air = reg.lookup("base:air").unwrap();
    world.set_block(desk, air);
    let dropped = flush(&mut site, &mut world);
    assert_eq!(dropped.len(), 1);
    assert_eq!(dropped[0].0, desk);
    assert_eq!(dropped[0].1.get("plate"), Some(&10));
}

#[test]
fn save_load_roundtrip_and_rejects_bad_payloads() {
    let (reg, [desk_id, bench_id, site_id, water_id]) = build_registry();
    let mut site = new_site(&reg);
    let mut world = World::new();
    let mut depot = MemoryDepot::default();

    let desk = BlockPos::new(0, 0, 0);
    let bench = BlockPos::new(2, 0, 0);
    let build_site = BlockPos::new(40, 0, 0);
    place(&mut world, desk, desk_id);
    place(&mut world, bench, bench_id);
    place(&mut world, build_site.offset([1, -1, 0]), water_id);
    place(&mut world, build_site, site_id);
    flush(&mut site, &mut world);
    site.set_power(desk, true);
    site.set_power(build_site, true);
    assert!(site.press(desk, "contract_take:small"));
    depot.put(desk, "rod", 4);
    site.advance(5_000, &mut depot);

    let saved = site.save();
    let mut restored = new_site(&reg);
    restored.load(&saved).unwrap();
    restored.set_power(desk, true);
    restored.set_power(build_site, true);
    assert_eq!(restored.office_view(desk), site.office_view(desk));
    assert_eq!(restored.site_view(build_site), site.site_view(build_site));
    assert_eq!(restored.demands(), site.demands());

    let mut depot_b = MemoryDepot::default();
    site.advance(BATCH_MS, &mut depot);
    restored.advance(BATCH_MS, &mut depot_b);
    assert_eq!(depot.got(desk, "ore"), 8);
    assert_eq!(depot_b.got(desk, "ore"), 8);
    assert_eq!(restored.office_view(desk), site.office_view(desk));

    // 拒收空、截断、非法 JSON、版本不符及缺字段载荷，且不破坏现有状态。
    let before = restored.office_view(desk);
    let truncated = &saved[..saved.len() / 2];
    let mut bad_version_val: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    bad_version_val["version"] = serde_json::json!(2);
    let bad_version = serde_json::to_vec(&bad_version_val).unwrap();
    let missing_fields = r#"{"version":1}"#;
    for payload in [
        &b""[..],
        truncated,
        b"not-json",
        bad_version.as_slice(),
        missing_fields.as_bytes(),
    ] {
        assert!(restored.load(payload).is_err());
        assert_eq!(restored.office_view(desk), before);
    }
}

#[test]
fn step_size_determinism_and_far_coord_isolation() {
    let (reg, [desk_id, bench_id, _site_id, _water_id]) = build_registry();
    let desk = BlockPos::new(0, 0, 0);
    let bench = BlockPos::new(1, 0, 0);

    let run = |step: u64| {
        let mut site = new_site(&reg);
        let mut world = World::new();
        let mut depot = MemoryDepot::default();
        place(&mut world, desk, desk_id);
        place(&mut world, bench, bench_id);
        flush(&mut site, &mut world);
        site.set_power(desk, true);
        assert!(site.press(desk, "contract_take:small"));
        depot.put(desk, "rod", 4);
        site.advance(BATCH_MS + 500, &mut depot);
        assert!(site.press(desk, "contract_take:large"));
        depot.put(desk, "plate", 32);
        let mut elapsed = 0;
        while elapsed < 30_000 {
            site.advance(step, &mut depot);
            elapsed += step;
        }
        (site.office_view(desk), depot.output)
    };
    assert_eq!(run(50), run(250));
    assert_eq!(run(50), run(1_000));

    // 远 64 位坐标与原点完全隔离，且存档往返不截断。
    let far_a = BlockPos::new(1_000_000_000_000, 0, -1_000_000_000_000);
    let far_bench = BlockPos::new(1_000_000_000_003, 0, -1_000_000_000_000);
    let far_b = BlockPos::new(1_000_000_000_100, 0, -1_000_000_000_000);
    let mut site = new_site(&reg);
    let mut world = World::new();
    let mut depot = MemoryDepot::default();
    for (p, id) in [
        (desk, desk_id),
        (far_a, desk_id),
        (far_bench, bench_id),
        (far_b, desk_id),
    ] {
        place(&mut world, p, id);
    }
    flush(&mut site, &mut world);
    let demands: BTreeMap<BlockPos, u64> = site.demands().into_iter().collect();
    assert_eq!(demands.get(&desk), Some(&DESK_POWER));
    assert_eq!(demands.get(&far_a), Some(&(DESK_POWER + BENCH_POWER)));
    assert_eq!(demands.get(&far_b), Some(&DESK_POWER));

    site.set_power(far_a, true);
    assert!(site.press(far_a, "contract_take:small"));
    depot.put(far_a, "rod", 4);
    site.advance(BATCH_MS + 100, &mut depot);
    assert_eq!(depot.got(far_a, "ore"), 8);
    assert_eq!(depot.got(far_b, "ore"), 0);
    assert_eq!(depot.got(desk, "ore"), 0);

    let saved = site.save();
    let mut reloaded = new_site(&reg);
    reloaded.load(&saved).unwrap();
    reloaded.set_power(far_a, true);
    assert_eq!(reloaded.office_view(far_a), site.office_view(far_a));
    assert_eq!(reloaded.office_view(far_b), site.office_view(far_b));
}
