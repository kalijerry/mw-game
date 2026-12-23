//! 三轴天仪（大型催化熔炉）整机：照蓝图搭好、供电、喂料，再看它一次开多少批。
//!
//! 手算（暂定数值）：6 档线圈一次 8 批，每批 300 每秒，共 2,400，在 6 档口的 7,290 以内；
//! 20 秒后 8 批一起出，每批催化合金锭 8、残液 900 毫升，共 64 锭、7,200 毫升。
//! 7 档线圈一次 32 批共 9,600，6 档口只载得动 24 批。

use mw_factory_host::FactoryState;
use mw_machine::{Machine, SiteKind, SiteSpec};
use mw_mod_endgame_site::CATALYST_SMELTS;
use mw_mod_logistics::site::Containers;
use mw_mod_structure::{gyro_forge_blueprint, Slot};
use mw_power::SourceKind;
use mw_world::spectacle::SpectacleKind;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Chunk, Registry, World, AIR};
use std::collections::BTreeSet;

mod support;

const O: BlockPos = BlockPos::new(8, 4, 8);

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    /// 蓝图里的最后一格，拆装用。
    last: (BlockPos, BlockId),
    coils: Vec<BlockPos>,
}

impl Site {
    /// 搭好整机，在能量口上方接一根电缆和一个电源。
    fn open(coil: u8) -> Self {
        let reg = support::registry();
        let forge = gyro_forge_blueprint(&reg).expect("默认方块表应含天仪的全部方块");
        let coils = [6, 7].map(|n| {
            reg.lookup(&format!("base:catalyst_forge_coil_t{n}"))
                .unwrap()
        });
        let mut cells = vec![(O, forge.controllers[0])];
        for cell in &forge.cells {
            let (Slot::Shell { allowed, .. } | Slot::Port { allowed, .. }) = &cell.slot;
            let block = match allowed.contains(&coils[0]) {
                true => coils[usize::from(coil - 6)],
                false => allowed[0],
            };
            cells.push((O.offset(cell.at), block));
        }
        let mut world = World::new();
        let chunks: BTreeSet<_> = cells.iter().map(|(p, _)| p.chunk()).collect();
        for chunk in chunks {
            world.insert_chunk(chunk, Chunk::filled(AIR));
        }
        world.drain_events();
        for &(pos, block) in &cells {
            world.set_block(pos, block);
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let chests = Containers::new(&reg, 64);
        let coil = coils[usize::from(coil - 6)];
        let mut site = Self {
            last: *cells.last().unwrap(),
            coils: cells.iter().filter(|c| c.1 == coil).map(|c| c.0).collect(),
            reg,
            world,
            state,
            chests,
        };
        let above = site.part("energy_port_t6").offset([0, 1, 0]);
        site.put(above, "cable_t6");
        let source = above.offset([0, 1, 0]);
        let spec = SiteSpec {
            tier: 6,
            width: 1,
            priority: 0,
            kind: SiteKind::Source {
                kind: SourceKind::Free,
                max_output: 7_290,
            },
        };
        let f = &mut site.state.industry.shop.factory;
        f.set_site_terminals_for("test", &[(source, spec)]);
        site.flush();
        let f = &mut site.state.industry.shop.factory;
        let i = f.power.site_source(source).unwrap();
        f.plant.grid_mut().set_free_output(i, 7_290);
        site
    }

    /// 蓝图里 `base:catalyst_forge_<key>` 那一格。
    fn part(&self, key: &str) -> BlockPos {
        let block = self
            .reg
            .lookup(&format!("base:catalyst_forge_{key}"))
            .unwrap();
        let near = (-8..=8).flat_map(|x| (-4..=4).map(move |z| O.offset([x, 0, z])));
        let mut found = near.filter(|&p| self.world.block(p) == Some(block));
        found.next().expect("控制台上应有这个口")
    }

    fn put(&mut self, at: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at, id);
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    fn with<R>(&mut self, key: &str, f: impl FnOnce(&mut Machine) -> R) -> R {
        let at = self.part(key);
        self.state.industry.with_machine(at, f).unwrap()
    }

    /// 每一步补满锭料和催化液、收走产物和残液，走 `seconds` 秒，返回收到的锭和残液。
    fn run(&mut self, seconds: u32) -> (u32, u64) {
        let items = self.state.industry.items();
        let id = |key: &str| items.id(key).unwrap().0;
        let feed = CATALYST_SMELTS[1]
            .inputs
            .iter()
            .map(|&(k, n)| (id(k), n * 8));
        let feed: Vec<_> = feed.collect();
        let ingot = id("catalyst_alloy_ingot");
        let fluid = self
            .state
            .industry
            .shop
            .fluid_id("catalyst_fluid_t6")
            .unwrap();
        let (mut made, mut residue) = (0, 0);
        for _ in 0..seconds {
            self.with("item_in", |m| {
                for &(item, n) in &feed {
                    let held = m.input.count(item);
                    m.input.insert(item, n.saturating_sub(held));
                }
            });
            self.with("catalyst_in", |m| {
                let mut tank = m.tanks_in[0].write().unwrap();
                let room = tank.space();
                tank.fill(fluid, room).unwrap();
            });
            self.state.advance(1_000).unwrap();
            made += self.with("item_out", |m| {
                let n = m.output.count(ingot);
                m.output.extract(ingot, n);
                n
            });
            residue += self.with("residue_out", |m| {
                let mut tank = m.tanks_out[0].write().unwrap();
                let held = tank.contents().map_or(0, |c| c.1);
                tank.drain(held);
                u64::from(held)
            });
        }
        (made, residue)
    }

    fn batches(&self) -> u32 {
        self.state.catalyst_forges.reading(O).unwrap().batches
    }

    /// 这座天仪的景象有多亮；没成形时没有。
    fn glow(&self) -> Option<u16> {
        let seen = self.state.spectacles(&self.world).into_iter();
        let mut gyros = seen.filter(|(_, s)| matches!(s.kind, SpectacleKind::Gyro { .. }));
        gyros.next().map(|(at, s)| {
            assert_eq!((at, s.at), (O, O));
            s.permille
        })
    }
}

#[test]
fn a_whole_gyro_runs_eight_batches_at_once_and_glows() {
    let mut s = Site::open(6);
    assert!(s.state.structures.formed(O));
    assert_eq!(s.glow(), Some(0));
    s.run(5);
    assert_eq!(s.glow(), Some(1000));
    let (made, residue) = s.run(20);
    assert_eq!((s.batches(), made, residue), (8, 64, 7_200));

    // 拆掉一格就散了，不再转也不再亮；补上接着炼。
    let (last, block) = s.last;
    s.world.set_block(last, AIR);
    s.flush();
    assert_eq!(s.glow(), None);
    s.world.set_block(last, block);
    s.flush();
    s.run(1);
    assert_eq!(s.glow(), Some(1000));
}

#[test]
fn the_port_caps_the_batches_and_one_lower_coil_holds_the_forge_back() {
    let mut s = Site::open(7);
    // 催化液每秒补 4 批的量：第 6 秒左右开满 24 批，第 26 秒前后全部完工，下一轮要到 41 秒。
    // 要是照 32 批开，功率不够，会一直停着。
    s.run(30);
    assert_eq!(s.batches(), 24);

    let mut s = Site::open(7);
    let coil = s.coils[100];
    s.put(coil, "catalyst_forge_coil_t6");
    s.flush();
    s.run(30);
    assert_eq!(s.batches(), 8);
}
