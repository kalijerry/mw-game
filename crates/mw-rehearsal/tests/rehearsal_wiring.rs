//! 预演模块跨层接线测试：快照编解码校验、64 位坐标、邻块抓取、
//! 固定槽过滤、步长无关性与改动（下单/锁配方/维持库存）边界。

use mw_factory_host::{ChestSource, FactoryState, SourceSlot};
use mw_mod_logistics::site::Containers;
use mw_rehearsal::{
    block_table, capture, catalog, BlockInfo, Capture, Change, ChestSnap, ChunkRuns, Rehearsal,
    Slot, Snapshot,
};
use mw_runtime::PackPlan;
use mw_world::{
    BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Registry, World, AIR, CHUNK_VOLUME,
};
use std::collections::BTreeMap;

const ORIGIN: BlockPos = BlockPos::new(2, 4, 8);
const STEP_MS: u64 = 50;

fn pos_at(dx: Coord) -> BlockPos {
    BlockPos::new(ORIGIN.x + dx, ORIGIN.y, ORIGIN.z)
}

fn arr(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

fn build_plan() -> PackPlan {
    let all = mw_packs::builtin().manifests();
    let ids = ["machine", "logistics", "structure", "power", "fluidfield"];
    PackPlan {
        ordered: ids
            .iter()
            .map(|id| *all.iter().find(|m| m.id == *id).unwrap())
            .collect(),
    }
}

struct ReadOnlyChests(BTreeMap<[Coord; 3], Vec<Option<SourceSlot>>>);

impl ChestSource for ReadOnlyChests {
    fn slots(&self, pos: [Coord; 3]) -> Option<Vec<Option<SourceSlot>>> {
        self.0.get(&pos).cloned()
    }
    fn write(
        &mut self,
        _: [Coord; 3],
        _: usize,
        _: &[(usize, Option<(u32, u32)>)],
    ) -> Vec<(u32, u32)> {
        unreachable!("快照只读，不应写回箱子")
    }
}

struct Fixture {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Fixture {
    fn open(line: &[&str]) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = catalog(&build_plan()).unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 7, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        for (dx, name) in line.iter().enumerate() {
            let id = reg.lookup(&format!("base:{name}")).unwrap();
            world.set_block(pos_at(dx as Coord), id);
        }
        let chests = Containers::new(&reg, 64);
        let mut s = Self {
            reg,
            world,
            state,
            chests,
        };
        s.step(0);
        s
    }

    fn step(&mut self, ms: u64) {
        let ev = self.world.drain_events();
        self.state
            .on_events_with_chests(&self.world, &ev, &ev, &mut self.chests);
        self.state.advance(ms).unwrap();
    }

    fn snapshot(&mut self, chest_pos: Option<BlockPos>) -> Snapshot {
        let mut map = BTreeMap::new();
        if let Some(p) = chest_pos {
            let chest = self.chests.chest_at(&self.world, p).unwrap();
            let slots = chest
                .read()
                .unwrap()
                .slots()
                .iter()
                .map(|s| s.map(|s| SourceSlot::Plain(s.item, s.count)))
                .collect();
            map.insert(arr(p), slots);
        }
        let source = ReadOnlyChests(map);
        let (blocks, plan) = (block_table(&self.reg), build_plan());
        let chests = &self.chests;
        capture(Capture {
            state: &mut self.state,
            world: &self.world,
            blocks: &blocks,
            is_container: &|id| chests.is_container_block(id),
            plan: &plan,
            seed: 7,
            chests: &source,
        })
        .unwrap()
    }
}

fn minimal_snapshot() -> Snapshot {
    let air = BlockInfo {
        name: "base:air".into(),
        solid: false,
        opaque: false,
    };
    let stone = BlockInfo {
        name: "base:stone".into(),
        solid: true,
        opaque: true,
    };
    Snapshot {
        seed: -42,
        clock_ms: 12_345,
        packs: vec!["machine".into()],
        blocks: vec![air, stone],
        chunks: vec![ChunkRuns {
            pos: ChunkPos::new(1_i64 << 40, -3, -(1_i64 << 35)),
            runs: vec![(0, CHUNK_VOLUME as u32)],
        }],
        domains: vec![("demo".into(), vec![1, 2, 3])],
        chests: vec![ChestSnap {
            pos: [1_i64 << 42, 64, -(1_i64 << 38)],
            cap: Some(512),
            slots: vec![
                Slot::Empty,
                Slot::Stack("copper_dust".into(), 7),
                Slot::Fixed,
            ],
        }],
    }
}

#[test]
fn snapshot_codec_round_trip_and_rejection() {
    let base = minimal_snapshot();
    let encoded = base.encode();
    let decoded = Snapshot::decode(&encoded).unwrap();
    assert_eq!((&decoded, decoded.encode()), (&base, encoded.clone()));
    let last = encoded.len() - 1;
    assert_eq!(encoded[last], 2);
    for (idx, val) in [(0, 0x00), (4, 99), (last, 3)] {
        let mut bad = encoded.clone();
        bad[idx] = val;
        assert!(Snapshot::decode(&bad).is_err());
    }
    let mut extra = encoded.clone();
    extra.push(0);
    assert!(Snapshot::decode(&extra).is_err() && Snapshot::decode(&encoded[..last]).is_err());

    for runs in [
        vec![(9, CHUNK_VOLUME as u32)],
        vec![(0, CHUNK_VOLUME as u32 - 1)],
        vec![(0, CHUNK_VOLUME as u32), (1, 1)],
    ] {
        let mut s = base.clone();
        s.chunks[0].runs = runs;
        assert!(Snapshot::decode(&s.encode()).is_err());
    }

    // 超大数量字段不应触发预分配崩溃。
    let mut huge = Vec::from(*b"MWRH\x01");
    huge.extend_from_slice(&[0; 16]);
    huge.extend_from_slice(&u32::MAX.to_le_bytes());
    assert!(Snapshot::decode(&huge).is_err());
}

#[test]
fn load_rejects_bad_pack_or_block_table_and_capture_keeps_neighbors() {
    let mut fx = Fixture::open(&["generator", "cable", "crusher"]);
    fx.world
        .insert_chunk(ChunkPos::new(1, 0, 0), Chunk::filled(AIR));
    fx.world
        .insert_chunk(ChunkPos::new(5, 0, 0), Chunk::filled(AIR));
    let snap = fx.snapshot(None);

    let coords: Vec<ChunkPos> = snap.chunks.iter().map(|c| c.pos).collect();
    assert!(coords.contains(&ChunkPos::new(0, 0, 0)));
    assert!(coords.contains(&ChunkPos::new(1, 0, 0)));
    assert!(!coords.contains(&ChunkPos::new(5, 0, 0)));
    assert_eq!(snap.blocks, block_table(&fx.reg));

    let mut bad_pack = snap.clone();
    bad_pack.packs.push("nonexistent_pack".into());
    assert!(Rehearsal::load(&bad_pack).is_err());

    let mut bad_table = snap;
    bad_table.blocks[0].name = "base:not_air".into();
    assert!(Rehearsal::load(&bad_table).is_err());
}

#[test]
fn fixed_slots_and_step_sizes_keep_reports_consistent() {
    let mut fx = Fixture::open(&["generator", "cable", "crusher", "pipe_t0", "chest"]);
    assert!(fx.state.conduits.set_arrow(&fx.world, pos_at(3), pos_at(4)));
    fx.step(0);
    assert_eq!(fx.state.industry.add_fuel(pos_at(0), "coal", 32), 32);
    let ore = fx.state.industry.items().id("copper_ore").unwrap().0;
    fx.state
        .industry
        .with_machine(pos_at(2), |m| m.input.insert(ore, 6))
        .unwrap();

    let mut snap = fx.snapshot(Some(pos_at(4)));
    snap.chests[0].slots[0] = Slot::Fixed;
    let decoded = Snapshot::decode(&snap.encode()).unwrap();

    let mut fine = Rehearsal::load(&decoded).unwrap();
    fine.run(0, STEP_MS).unwrap();
    assert_eq!(fine.report().elapsed_ms, 0);
    fine.run(15_000, STEP_MS).unwrap();

    let mut coarse = Rehearsal::load(&decoded).unwrap();
    coarse.run(4_000, 200).unwrap();
    coarse.run(11_000, 500).unwrap();

    let r = fine.report();
    assert_eq!(r, coarse.report());
    assert!(r.totals.contains_key("copper_dust"));
    assert!(r.names.contains_key("copper_dust"));
    let sorted: Vec<[Coord; 3]> = r.machines.iter().map(|m| m.pos).collect();
    let mut expect = sorted.clone();
    expect.sort();
    assert_eq!(sorted, expect);
}

#[test]
fn change_target_recipe_and_order_validate_and_report_routes() {
    let mut fx = Fixture::open(&["generator", "cable", "crusher", "route_node"]);
    let mut preview = Rehearsal::load(&fx.snapshot(None)).unwrap();
    let (node, crusher) = (arr(pos_at(3)), arr(pos_at(2)));

    let target = |item: &str, keep| Change::Target {
        node,
        item: item.into(),
        keep,
    };
    preview.apply(&target("copper_dust", 10)).unwrap();
    preview.apply(&target("copper_dust", 25)).unwrap();
    assert!(preview.apply(&target("no_such_item", 5)).is_err());

    let report = preview.report();
    let (_, lines) = report.routes.iter().find(|(p, _)| *p == node).unwrap();
    let maintains: Vec<&str> = lines
        .iter()
        .map(String::as_str)
        .filter(|l| l.starts_with("route:add:maintain:"))
        .collect();
    assert_eq!(maintains, vec!["route:add:maintain:copper_dust:25"]);

    let before = preview.report();
    let order = Change::Order {
        desk: crusher,
        item: "copper_dust".into(),
        qty: 4,
    };
    assert!(preview.apply(&order).is_err());
    assert_eq!(preview.report(), before);

    let m = before.machines.iter().find(|m| m.pos == crusher).unwrap();
    let first = m.recipes.first().expect("粉碎机应至少有一个配方").0;
    preview
        .apply(&Change::Recipe {
            at: crusher,
            recipe: Some(first),
        })
        .unwrap();
    preview
        .apply(&Change::Recipe {
            at: crusher,
            recipe: None,
        })
        .unwrap();
}
