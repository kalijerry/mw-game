//! 全厂统筹在真厂房里跑：两座炼钢厂各装厂务口，同一张库网上下一张总单，
//! 矿煤从盘里领、钢板收回盘里，两座都有活干。

use super::super::super::domain_tests::registry_of;
use super::super::super::plant_run_tests::raise;
use super::*;
use crate::authority::chests::ChestHost;
use crate::authority::terrain::TerrainSnapshot;
use mw_vault_host::SupplyOp;
use mw_works::DeskState;
use mw_world::{BlockAccess, Face, AIR};

const TICK: u64 = 50;
const HOMES: [BlockPos; 2] = [BlockPos::new(0, 80, 0), BlockPos::new(160, 80, 0)];
const DESK: BlockPos = BlockPos::new(80, 120, 0);

fn everything() -> PackPlan {
    let ids = "machine logistics structure power fluidfield blocks magic endgame vault plant";
    let all = mw_packs::builtin().manifests().into_iter();
    PackPlan {
        ordered: all.filter(|m| ids.split(' ').any(|i| i == m.id)).collect(),
    }
}

struct Yard {
    host: FactoryHost,
    chests: ChestHost,
    snap: TerrainSnapshot,
    revs: BTreeMap<[Coord; 3], u64>,
    fills: Vec<BlockPos>,
    now: u64,
}

/// 从已有的线缆出发，在空气里找一条最短的路接到 `to`，沿路铺线。
fn wire(world: &mut World, lines: &mut BTreeSet<BlockPos>, to: BlockPos, line: BlockId) {
    let mut from: BTreeMap<BlockPos, BlockPos> = lines.iter().map(|&p| (p, p)).collect();
    let mut queue: std::collections::VecDeque<BlockPos> = lines.iter().copied().collect();
    let last = loop {
        let at = queue.pop_front().expect("接得到");
        let near = Face::ALL.map(|f| at.neighbor(f));
        if near.contains(&to) {
            break at;
        }
        for p in near {
            if world.block(p) == Some(AIR) && !from.contains_key(&p) {
                from.insert(p, at);
                queue.push_back(p);
            }
        }
    };
    let mut at = last;
    while lines.insert(at) {
        world.set_block(at, line);
        at = from[&at];
    }
}

impl Yard {
    fn open() -> Self {
        let plan = everything();
        let reg = registry_of(&plan);
        let id = |name: &str| reg.lookup(&format!("base:{name}")).expect(name);
        let sites = HOMES.map(|at| raise("steel_hall", &reg, at));
        let mut world = World::new();
        let mut gates = Vec::new();
        for site in &sites {
            for (pos, chunk) in site.world.shared_chunks() {
                world.insert_chunk(pos, (*chunk).clone());
            }
        }
        for x in -3..13 {
            for (y, z) in (4..9).flat_map(|y| (-3..3).map(move |z| (y, z))) {
                let pos = ChunkPos::new(x, y, z);
                if world.chunk(pos).is_none() {
                    world.insert_chunk(pos, Chunk::filled(AIR));
                }
            }
        }
        let rack = DESK.offset([2, 0, 0]);
        world.set_block(DESK, id("works_desk"));
        world.set_block(rack, id("vault_rack"));
        world.set_block(DESK.offset([1, 0, 0]), id("vault_line_light"));
        world.set_block(DESK.offset([1, 1, 0]), id("vault_hub_core"));
        world.set_block(DESK.offset([-1, 0, 0]), id("cable_t5"));
        world.set_block(DESK.offset([-2, 0, 0]), id("creative_source"));
        let mut lines = BTreeSet::from([DESK.offset([1, 0, 0])]);
        for site in &sites {
            for &port in site.ins.iter().chain(&site.outs) {
                // 口嵌在墙上，外面那一格先从线缆这边走得到。
                let outside = Face::ALL.map(|f| port.neighbor(f));
                let gate = outside.into_iter().find(|&p| open_sky(&world, p));
                let gate = gate.expect("口外面有空地");
                world.set_block(gate, id("works_gate"));
                gates.push(gate);
            }
        }
        for &gate in &gates {
            wire(&mut world, &mut lines, gate, id("vault_line_light"));
        }
        let wire_tables = pack_wire::build(&plan).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
        let host = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store);
        let chunks: BTreeMap<_, _> = (world.shared_chunks())
            .map(|(p, c)| (p, (*c).clone()))
            .collect();
        let mut yard = Self {
            host: host.unwrap().unwrap(),
            chests: ChestHost::new(Arc::new(wire_tables.0)),
            revs: chunks.keys().map(|p| ([p.x, p.y, p.z], 1)).collect(),
            snap: TerrainSnapshot {
                log: Default::default(),
                placements: 1,
                chunks,
            },
            fills: sites.iter().flat_map(|s| s.fills.clone()).collect(),
            now: 0,
        };
        yard.run(1);
        let net = &mut yard.host.vault.as_mut().unwrap().net;
        let disk = mw_vault_host::disk_for("vault_disk_5").unwrap();
        net.racks().insert(rack, 0, disk).unwrap();
        yard
    }

    /// 走几秒；两座厂的氧气和水一直给满。
    fn run(&mut self, seconds: u64) {
        for _ in 0..seconds {
            for (i, &at) in self.fills.iter().enumerate() {
                let fluid = ["oxygen", "water"][i % 2];
                let id = self.host.state.industry.shop.fluid_id(fluid).unwrap();
                (self.host.state.industry).with_machine(at, |tank| {
                    tank.tanks_in[0].write().unwrap().fill(id, 1_000).ok()
                });
            }
            for _ in 0..1_000 / TICK {
                self.now += TICK;
                let boxes = &mut self.chests.containers;
                (self.host)
                    .step_chests(&self.snap, &self.revs, self.now, boxes)
                    .unwrap();
            }
        }
    }

    fn put(&mut self, item: &str, n: u64) {
        let give = VaultOp::Supply(SupplyOp {
            give: vec![(item.into(), n)],
            ..Default::default()
        });
        assert!(self.host.vault_apply([DESK.x, DESK.y, DESK.z], &give));
    }

    fn stock(&mut self, item: &str) -> u64 {
        let all = self.host.vault_stock([DESK.x, DESK.y, DESK.z]).unwrap();
        all.get(item).copied().unwrap_or(0).into()
    }
}

/// 往上一路都是空气：在厂房外面。
fn open_sky(world: &World, at: BlockPos) -> bool {
    (0..40).all(|up| matches!(world.block(at.offset([0, up, 0])), None | Some(AIR)))
}

#[test]
fn one_order_keeps_two_steel_halls_busy() {
    let mut yard = Yard::open();
    yard.run(12);
    let view = yard.host.state.works_desk(DESK).unwrap();
    assert_eq!((view.floors, view.state), (2, DeskState::Idle), "{view:?}");
    yard.put("coal", 200);
    yard.put("iron_ore", 300);
    while yard.host.state.works_desk(DESK).unwrap().qty != 64 {
        yard.host.state.press_site(DESK, "works_qty").unwrap();
    }
    yard.host
        .state
        .press_site(DESK, "works:plate_steel")
        .unwrap();
    let mut worked = BTreeSet::new();
    for _ in 0..90 {
        yard.run(5);
        let view = yard.host.state.works_desk(DESK).unwrap();
        worked.extend(view.lines.iter().map(|l| l.floor));
        if yard.stock("plate_steel") >= 64 {
            break;
        }
    }
    let view = yard.host.state.works_desk(DESK).unwrap();
    let halls = HOMES.map(|at| yard.host.state.plant_view(at));
    assert!(yard.stock("plate_steel") >= 64, "{view:?} {halls:?}");
    assert_eq!(worked, BTreeSet::from(HOMES), "两座厂都分到活");
    // 16 块钢板吃 8 煤 12 矿，64 块是 32 煤 48 矿；领料按整批取整，每座厂至多多领一批。
    let used = (200 - yard.stock("coal"), 300 - yard.stock("iron_ore"));
    assert!((32..=48).contains(&used.0), "{used:?}");
    assert!((48..=72).contains(&used.1), "{used:?}");

    // 把跑完的工厂交给服务端：下一次巡查时任务书打勾。
    let (_dir, mut st) = server();
    st.quests_for_test(&["works:order_done"]);
    assert!(!st.quest_done_for_test("works:order_done"));
    st.factory = Some(yard.host);
    crate::authority::quest::step(&mut st).unwrap();
    assert!(st.quest_done_for_test("works:order_done"));
}
