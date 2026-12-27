//! 发射场接线：认出方块、配套、供电、进出货、拆除与存档。

use mw_mod_launch::{
    Blocks, LaunchIo, LaunchSite, Model, Phase, SiteStall, IDLE_POWER, LAUNCH_POWER, TOWER_REACH,
};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World};
use std::collections::BTreeMap;

const PAD: BlockPos = BlockPos::new(40, 8, 40);
const DOCK: BlockPos = BlockPos::new(10, 8, 40);
const TOWER: BlockPos = BlockPos::new(50, 8, 40);
const DESK: BlockPos = BlockPos::new(4, 8, 4);
const ROCKET: u32 = 7;
const CAN: u32 = 8;
const DUST: u32 = 9;

/// 各处的进货格和出货格。
#[derive(Default)]
struct Slots {
    inp: BTreeMap<(BlockPos, u32), u64>,
    out: BTreeMap<(BlockPos, u32), u64>,
    jammed: bool,
}

impl LaunchIo for Slots {
    fn take(&mut self, at: BlockPos, item: u32, n: u64) -> u64 {
        let have = self.inp.entry((at, item)).or_default();
        let got = n.min(*have);
        *have -= got;
        got
    }

    fn put(&mut self, at: BlockPos, item: u32, n: u64) -> u64 {
        let n = if self.jammed { 0 } else { n };
        *self.out.entry((at, item)).or_default() += n;
        n
    }
}

struct Field {
    world: World,
    site: LaunchSite,
    slots: Slots,
    reg: Registry,
}

fn fresh(reg: &Registry) -> LaunchSite {
    let names = Blocks {
        pad: "pad",
        dock: "dock",
        tower: "tower",
        desk: "desk",
    };
    let model = Model {
        cargo: None,
        rocket: ROCKET,
        cans: 4,
        mission_ms: 60_000,
        gains: vec![(DUST, 3)],
        booster: None,
        batches: 1,
        batch_gap_ms: 0,
    };
    LaunchSite::new(reg, names, Some(CAN), vec![model])
}

impl Field {
    fn new() -> Self {
        let mut reg = Registry::new();
        for name in ["pad", "dock", "tower", "desk", "stone"] {
            let def = BlockDef::solid(&format!("base:{name}"), 1);
            reg.register(def).unwrap();
        }
        let mut world = World::new();
        for (x, z) in (0..6).flat_map(|x| (0..4).map(move |z| (x, z))) {
            world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(mw_world::AIR));
        }
        world.drain_events();
        let site = fresh(&reg);
        Self {
            world,
            site,
            slots: Slots::default(),
            reg,
        }
    }

    /// 四样都摆好、有电。
    fn whole() -> Self {
        let mut f = Self::new();
        for (at, name) in [
            (PAD, "pad"),
            (DOCK, "dock"),
            (TOWER, "tower"),
            (DESK, "desk"),
        ] {
            f.set(at, name);
        }
        f.site.set_power(DESK, true);
        f
    }

    fn set(&mut self, at: BlockPos, name: &str) -> Vec<(BlockPos, BTreeMap<u32, u64>)> {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at, id);
        let events = self.world.drain_events();
        self.site.apply(&self.world, &events)
    }

    fn stock(&mut self) {
        self.slots.inp.insert((DOCK, ROCKET), 1);
        self.slots.inp.insert((PAD, CAN), 10);
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms / 50 {
            self.site.advance(50, &mut self.slots);
        }
    }

    fn stall(&self) -> Option<SiteStall> {
        self.site.view(PAD).unwrap().stall
    }
}

#[test]
fn a_site_says_the_first_thing_it_lacks() {
    let mut f = Field::new();
    f.set(PAD, "pad");
    assert_eq!(f.stall(), Some(SiteStall::NoTower));
    f.set(PAD.offset([TOWER_REACH + 1, 0, 0]), "tower");
    assert_eq!(f.stall(), Some(SiteStall::NoTower), "太远的不算");
    f.set(TOWER, "tower");
    assert_eq!(f.stall(), Some(SiteStall::NoDock));
    f.set(DOCK, "dock");
    assert_eq!(f.stall(), Some(SiteStall::NoDesk));
    f.set(DESK, "desk");
    assert_eq!(f.stall(), Some(SiteStall::Power));
    f.site.set_power(DESK, true);
    assert_eq!(f.stall(), Some(SiteStall::NoRocket));
}

#[test]
fn a_rocket_goes_from_the_dock_to_the_sky_and_the_cargo_comes_back_to_the_dock() {
    let mut f = Field::whole();
    f.stock();
    assert_eq!(f.site.demands(), [(DESK, 0, IDLE_POWER)]);
    // 转运坞离台子 30 格，每秒走两格。
    f.run(14_950);
    assert!(matches!(
        f.site.view(DESK).unwrap().state.phase,
        Phase::Roll { left: 1, .. }
    ));
    f.run(50);
    assert_eq!(f.site.demands(), [(DESK, 0, LAUNCH_POWER)]);
    f.run(1_600 + 50 + 10_000);
    assert_eq!(f.site.view(TOWER).unwrap().state.flights.len(), 1);
    assert_eq!(f.site.view(PAD).unwrap().state.tank, 6);
    f.run(60_000);
    assert_eq!(f.slots.out[&(DOCK, DUST)], 3);
    assert_eq!(f.stall(), Some(SiteStall::NoRocket));
}

#[test]
fn an_unemptied_dock_keeps_the_goods_and_the_next_rocket_waits() {
    let mut f = Field::whole();
    f.stock();
    f.slots.jammed = true;
    f.run(100_000);
    f.slots.inp.insert((DOCK, ROCKET), 1);
    f.run(1_000);
    assert_eq!(f.stall(), Some(SiteStall::BayFull));
    assert_eq!(f.slots.inp[&(DOCK, ROCKET)], 1);
    f.slots.jammed = false;
    f.run(100);
    assert_eq!(f.slots.out[&(DOCK, DUST)], 3);
    assert_eq!(f.slots.inp[&(DOCK, ROCKET)], 0);
}

#[test]
fn breaking_the_pad_gives_back_the_rocket_and_every_can() {
    let mut f = Field::whole();
    f.stock();
    f.run(16_000);
    let got = f.set(PAD, "stone");
    assert_eq!(got, [(PAD, BTreeMap::from([(ROCKET, 1), (CAN, 10)]))]);
    assert_eq!(f.site.view(PAD), None);
    assert_eq!(f.site.view(DESK), None);
}

#[test]
fn a_saved_site_flies_on_and_damaged_bytes_are_refused() {
    let mut f = Field::whole();
    f.stock();
    f.run(30_000);
    let bytes = f.site.save();
    let mut back = fresh(&f.reg);
    back.load(&bytes).unwrap();
    assert_eq!(back.view(PAD), f.site.view(PAD));
    f.site = back;
    f.run(60_000);
    assert_eq!(f.slots.out[&(DOCK, DUST)], 3);
    let mut again = fresh(&f.reg);
    for cut in 0..bytes.len() {
        assert!(again.load(&bytes[..cut]).is_err());
    }
}

#[test]
fn each_part_serves_the_nearest_pad() {
    let mut f = Field::whole();
    let far = PAD.offset([30, 0, 0]);
    f.set(far, "pad");
    assert_eq!(f.site.pad_of(TOWER), Some(PAD));
    assert_eq!(f.site.pad_of(DOCK), Some(PAD));
    f.set(TOWER.offset([15, 0, 0]), "tower");
    assert_eq!(f.site.pad_of(TOWER.offset([15, 0, 0])), Some(far));
    assert_eq!(f.site.view(far).unwrap().stall, Some(SiteStall::NoDock));
}
