//! 数据中心端到端：图纸搭出机房、接电备料，交换机柜旁的控制核让库网分区的算力变多；
//! 断电、拆掉控制核都要掉回去，接回来再涨上去。
use super::*;
use mw_world::AIR;

const CORE: [i32; 3] = [21, 1, 8];
const LINE: [i32; 3] = [21, 1, 9]; // 终端经这段线缆接控制核。
const PANEL: [i32; 3] = [21, 1, 10];

struct Room {
    host: FactoryHost,
    world: World,
    reg: Registry,
    origin: BlockPos,
    revs: BTreeMap<[Coord; 3], u64>,
    server: mw_mod_containers::Containers,
    now: u64,
    _dir: tempfile::TempDir,
}

impl Room {
    /// 按小机房图纸搭好，接上电源、控制核和库网终端，料和水都备上。
    fn open() -> Self {
        let packs = mw_packs::builtin();
        let plan = PackPlan {
            ordered: packs.manifests(),
        };
        let mut reg = Registry::new();
        for stage in [
            mw_packs::BlockStage::Foundation,
            mw_packs::BlockStage::Structures,
            mw_packs::BlockStage::Tail,
        ] {
            packs.register_blocks_at(&plan, stage, &mut reg).unwrap();
        }
        let (items, _) = pack_wire::build(&plan).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
        let host = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store)
            .unwrap()
            .expect("factory");
        let print = mw_factory_host::HALL_PRINTS
            .iter()
            .find(|p| p.id == "data_shop")
            .expect("data_shop");
        let origin = BlockPos::new(0, 1, 0);
        let mut world = World::new();
        for x in 0..4 {
            for y in 0..2 {
                for z in 0..3 {
                    world.insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
                }
            }
        }
        let mut room = Room {
            host,
            world,
            reg,
            origin,
            revs: BTreeMap::new(),
            server: mw_mod_containers::Containers::new(Arc::new(items)),
            now: 0,
            _dir: dir,
        };
        // 先让宿主载入空区块，再一格格放下去，和玩家施工一样。
        room.step(100);
        let terminal = room.at(print.terminal);
        room.put(print.terminal, print.terminal_block);
        let air = |_| Some(AIR);
        let plan = print.plan(&room.reg, terminal, 0, air).expect("图纸方块");
        for (pos, block) in plan.gaps() {
            room.world.set_block(pos, block);
        }
        room.power(true);
        room.put(CORE, "vault_hub_core");
        room.put(LINE, "vault_line_light");
        room.put(PANEL, "vault_term");
        room.step(3_000);
        room.stock();
        room
    }

    fn at(&self, cell: [i32; 3]) -> BlockPos {
        let [x, y, z] = cell.map(Coord::from);
        BlockPos::new(self.origin.x + x, self.origin.y + y, self.origin.z + z)
    }

    fn put(&mut self, cell: [i32; 3], name: &str) {
        let name = format!("base:{}", name.trim_start_matches("base:"));
        let id = self.reg.lookup(&name).expect("方块");
        let pos = self.at(cell);
        self.world.set_block(pos, id);
    }

    fn remove(&mut self, cell: [i32; 3]) {
        let pos = self.at(cell);
        self.world.set_block(pos, AIR);
    }

    /// 东墙两个能量端口外面接上或拆掉电源。一个创造电源给不够整间机房，每口接两个。
    fn power(&mut self, on: bool) {
        for z in [4, 8] {
            self.put([25, 1, z], "cable_t6");
            for cell in [[26, 1, z], [25, 2, z]] {
                if on {
                    self.put(cell, "creative_source");
                } else {
                    self.remove(cell);
                }
            }
        }
    }

    fn stock(&mut self) {
        // 直接给老化合格的整机：这里只看算力，装配和老化在 mw-factory-host 的 datacenter_hall 里测。
        let items = [("server_node", 32)];
        let inlet = self.at([0, 1, 4]);
        let water_port = self.at([0, 1, 12]);
        let industry = &mut self.host.state.industry;
        for (item, n) in items {
            let id = industry.items().id(item).expect("物品").0;
            let put = industry.with_machine(inlet, |m| m.input.insert(id, n));
            assert_eq!(put, Some(n), "{item}");
        }
        let water = industry.shop.fluid_id("distilled_water").expect("蒸馏水");
        let filled = industry.with_machine(water_port, |m| {
            m.tanks_in[0].write().unwrap().fill(water, 8_000).is_ok()
        });
        assert_eq!(filled, Some(true));
    }

    /// 走服务端宿主完整的一步，和运行中的服务器同一条路。
    fn step(&mut self, ms: u64) {
        let chunks = (0..4)
            .flat_map(|x| (0..2).flat_map(move |y| (0..3).map(move |z| ChunkPos::new(x, y, z))))
            .map(|p| (p, self.world.chunk(p).expect("区块").clone()))
            .collect();
        let snap = crate::authority::terrain::TerrainSnapshot {
            log: Default::default(),
            placements: 0,
            chunks,
        };
        // 改过方块就换版本号，让宿主重新对照。
        if !self.world.drain_events().is_empty() {
            let rev = self.revs.values().next().copied().unwrap_or(0) + 1;
            for x in 0..4 {
                for y in 0..2 {
                    for z in 0..3 {
                        self.revs.insert([x, y, z], rev);
                    }
                }
            }
        }
        for _ in 0..ms / 100 {
            self.now += 100;
            self.host
                .step_chests(&snap, &self.revs, self.now, &mut self.server)
                .unwrap();
        }
    }

    /// 库网终端所在分区此刻拿到的（算力份数，订单路数）。
    fn supply(&mut self) -> (u32, u32) {
        let panel = self.at(PANEL);
        let net = &mut self.host.vault.as_mut().expect("库网").net;
        let site = net.network_mut_for_test().site();
        let key = site.zone_key(panel).expect("终端在网里");
        let zone = site.zones().into_iter().find(|z| z.key == key).unwrap();
        (zone.supply.units, zone.supply.slots)
    }
}

#[test]
fn the_vault_net_gains_and_loses_hall_compute() {
    let mut room = Room::open();
    // 服务器还在装配、上架，这张网只有控制核自带的算力。
    let core = room.supply().0;
    room.step(60_000);
    let running = room.supply().0;
    assert!(running >= core + 4, "机柜在跑：{core} -> {running}");

    room.power(false);
    room.step(5_000);
    assert_eq!(room.supply().0, core, "断电后掉回去");

    room.power(true);
    room.step(10_000);
    assert_eq!(room.supply().0, running, "来电后涨回来");

    // 拆掉交换机柜旁的控制核：终端那张网不再拿到机房的算力。
    room.remove(CORE);
    room.step(2_000);
    let cut = room.supply().0;
    assert!(cut < core && cut < running, "控制核没了：{cut}");

    room.put(CORE, "vault_hub_core");
    room.step(2_000);
    assert_eq!(room.supply().0, running, "接回来后涨回来");
}
