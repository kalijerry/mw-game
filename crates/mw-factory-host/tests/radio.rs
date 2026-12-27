//! 无线链路接进工厂：好坏两种塔址、同频互扰、遥控停机和读档；再从烟灰一路做到射频模块。
//! 数量照 `data/rf_chem.json` 手算。

use mw_factory_host::FactoryState;
use mw_machine::ItemIo;
use mw_mod_logistics::site::Containers;
use mw_radio::Payload;
use mw_save::{SaveError, StateStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Registry, World, AIR};
use std::collections::BTreeMap;

#[derive(Default)]
struct Mem(BTreeMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

const fn at(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

const CONSOLE: BlockPos = at(2, 20, 4);
const NEAR: BlockPos = at(3, 20, 4);
const FAR: BlockPos = at(100, 20, 4);
const TERMINAL: BlockPos = at(101, 20, 4);
const MACHINE: BlockPos = at(105, 20, 4);
const HILL: Coord = 50;

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Site {
    fn new() -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        mw_content::whole_machines::register_blocks(&mut reg).unwrap();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        // 两座塔相隔 100 格，整条路线都要载入。
        for x in 0..8 {
            world.insert_chunk(ChunkPos::new(x, 1, 0), Chunk::filled(AIR));
        }
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = match name {
            "air" => AIR,
            _ => self.reg.lookup(&format!("base:{name}")).expect(name),
        };
        self.world.set_block(pos, id);
        self.flush();
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    fn link(&mut self, band: &str) {
        self.put(CONSOLE, "radio_console");
        self.put(NEAR, &format!("antenna_{band}"));
        self.put(FAR, &format!("antenna_{band}"));
        self.put(TERMINAL, "radio_terminal");
        // 同一频段两座塔用不同频道。
        assert!(self.state.radio.next_channel(FAR));
    }

    fn payload(&self) -> Option<Payload> {
        self.state.radio.remotes(CONSOLE).first().map(|r| r.payload)
    }

    /// 在两塔之间垒一道 `n` 格厚的墙。
    fn hill(&mut self, n: Coord) {
        for dx in 0..n {
            self.put(at(HILL + dx, 20, 4), "iron_block");
        }
    }

    fn held(&self) -> bool {
        let factory = &self.state.industry.shop.factory;
        let id = factory.machines.machine_at(MACHINE).unwrap();
        factory.plant.machine(id).is_remote_off()
    }
}

#[test]
fn a_hill_stops_the_high_band_but_low_band_gets_over_it() {
    let mut high = Site::new();
    high.link("high");
    assert_eq!(high.payload(), Some(Payload::Survey));
    high.hill(3);
    assert_eq!(high.payload(), None);
    let mut low = Site::new();
    low.link("low");
    low.hill(3);
    assert_eq!(low.payload(), Some(Payload::Telemetry));
}

#[test]
fn remote_stop_needs_permission_and_survives_a_save() {
    let mut site = Site::new();
    site.link("mid");
    site.put(MACHINE, "soot_leacher");
    assert!(site.state.press_site(CONSOLE, "radio_stop_1").is_err());
    assert!(!site.held());
    site.state.press_site(TERMINAL, "radio_open").unwrap();
    site.state.press_site(CONSOLE, "radio_stop_1").unwrap();
    assert!(site.held());
    let remotes = site.state.radio_remotes(CONSOLE, |_| true);
    assert_eq!((remotes[0].1.total, remotes[0].1.running), (1, 0));

    let mut store = Mem::default();
    assert!(site.state.save_domains(&mut store).is_empty());
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut back, now) =
        FactoryState::open_restored(&site.reg, items, &recipes, 1, &mut store).unwrap();
    back.align(now, &mut store).unwrap();
    let remote = back.radio.remotes(CONSOLE)[0];
    assert!(remote.open && remote.stopped);

    // 收回遥控许可，机器放开。
    site.state.press_site(TERMINAL, "radio_open").unwrap();
    assert!(!site.held());
}

#[test]
fn two_towers_close_together_on_one_channel_jam() {
    let mut site = Site::new();
    site.link("mid");
    site.put(FAR.offset([0, 0, 8]), "antenna_mid");
    assert!(site.state.radio.next_channel(FAR.offset([0, 0, 8])));
    assert!(site.state.radio.antenna(FAR).unwrap().jammed);
    assert_eq!(site.payload(), None);
    site.state
        .press_site(FAR.offset([0, 0, 8]), "radio_channel")
        .unwrap();
    assert!(!site.state.radio.antenna(FAR).unwrap().jammed);
    assert_eq!(site.payload(), Some(Payload::Command));
}

/// 在一台接了五档电的机器里放料跑一批，返回指定产物的件数。
fn batch(
    site: &mut Site,
    machine: &str,
    items: &[(&str, u32)],
    fluid: Option<(&str, u64)>,
    out: &str,
) -> u32 {
    let spot = at(20, 20, 8);
    site.put(spot, machine);
    site.put(spot.offset([1, 0, 0]), "cable_t5");
    site.put(spot.offset([2, 0, 0]), "creative_source");
    let shop = &mut site.state.industry.shop;
    let source = spot.offset([2, 0, 0]);
    shop.factory.set_creative_tier(source, 5).unwrap();
    let id = |k: &str| shop.items().id(k).expect(k).0;
    let out = id(out);
    let items: Vec<_> = items.iter().map(|&(k, n)| (id(k), n)).collect();
    let fluid = fluid.map(|(k, n)| (shop.fluid_id(k).expect(k), n));
    shop.with_machine(spot, |m| {
        if let Some((liquid, n)) = fluid {
            m.tanks_in[0]
                .write()
                .unwrap()
                .fill(liquid, n.try_into().unwrap())
                .unwrap();
        }
        for &(item, n) in &items {
            ItemIo::insert(m, item, n);
        }
    })
    .unwrap();
    site.state.advance(120_000).unwrap();
    let shop = &site.state.industry.shop;
    let made = shop.read_machine(spot, |m| m.output.count(out)).unwrap();
    site.put(spot, "air");
    made
}

#[test]
fn soot_becomes_an_rf_module_and_the_arsenic_is_fixed() {
    let mut site = Site::new();
    let s = &mut site;
    let oxide = batch(
        s,
        "soot_leacher",
        &[("soot", 8)],
        Some(("water", 1000)),
        "arsenic_oxide",
    );
    assert_eq!(oxide, 2);
    let ingot = batch(
        s,
        "gaas_puller",
        &[("powder_gallium", 4), ("arsenic_oxide", 4)],
        Some(("argon", 1000)),
        "gaas_ingot",
    );
    assert_eq!(ingot, 2);
    let wafer = batch(
        s,
        "gaas_saw",
        &[("gaas_ingot", 1)],
        Some(("water", 250)),
        "gaas_wafer",
    );
    assert_eq!(wafer, 4);
    let epi = batch(
        s,
        "epitaxy_reactor",
        &[("gaas_wafer", 2), ("powder_gallium", 1)],
        Some(("argon", 500)),
        "gaas_epi",
    );
    assert_eq!(epi, 2);
    // 五档外延炉比满产档低一档：八颗管芯坏一颗。
    let die = batch(
        s,
        "epitaxy_reactor",
        &[("gaas_epi", 1), ("ingot_silver", 1)],
        Some(("argon", 250)),
        "rf_die",
    );
    assert_eq!(die, 7);
    let module = batch(
        s,
        "rf_bench",
        &[("rf_die", 4), ("wire", 4), ("plate_aluminum", 2)],
        None,
        "rf_module",
    );
    assert_eq!(module, 2);
    let cake = batch(
        s,
        "arsenic_fixer",
        &[("slaked_lime", 2)],
        Some(("arsenic_liquor", 1000)),
        "arsenic_cake",
    );
    assert_eq!(cake, 1);
}
