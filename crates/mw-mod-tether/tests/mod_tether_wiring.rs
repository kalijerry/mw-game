use mw_mod_tether::{
    Anchor, AnchorIo, Down, Pod, Stall, TetherSite, ANCHOR_POWER, DESIGN_KG, DOCK_SECTIONS,
    LOWER_MS, MANIFEST, MAX_CLIMBERS, MAX_STATIONS, POD_KG,
};
use mw_runtime::SemVer;
use mw_world::{BlockDef, BlockId, BlockPos, Chunk, Coord, LocalPos, Registry, World, WorldEvent};

const HI_X: Coord = 1_000_000_000_000;
const HI_Z: Coord = -2_000_000_000_000;

struct Fixture {
    world: World,
    site: TetherSite,
    anchor: BlockId,
    water: BlockId,
    stone: BlockId,
}

impl Fixture {
    fn new() -> Self {
        let mut reg = Registry::new();
        let anchor = reg.register(BlockDef::solid("base:anchor", 1)).unwrap();
        let water = reg.register(BlockDef::solid("base:water", 2)).unwrap();
        let stone = reg.register(BlockDef::solid("base:stone", 3)).unwrap();
        let site = TetherSite::new(&reg, "anchor");
        Self {
            world: World::new(),
            site,
            anchor,
            water,
            stone,
        }
    }

    fn place(&mut self, pos: BlockPos, id: BlockId) {
        let cpos = pos.chunk();
        if !self.world.is_loaded(cpos) {
            self.world.insert_chunk(cpos, Chunk::filled(BlockId(0)));
        }
        self.world.set_block(pos, id);
        let events = self.world.drain_events();
        let _ = self.site.apply(&self.world, &events);
    }
}

#[derive(Default)]
struct StockIo {
    segments: u32,
    climbers: u32,
    stations: u32,
    core: u32,
    pods: Vec<Pod>,
    delivered: Vec<Pod>,
    unloaded: Vec<(Pod, Down)>,
}

fn pop(n: &mut u32) -> bool {
    let next = n.checked_sub(1);
    *n = next.unwrap_or(0);
    next.is_some()
}

macro_rules! stock_fn {
    ($take:ident, $has:ident, $field:ident) => {
        fn $take(&mut self, _: BlockPos) -> bool {
            pop(&mut self.$field)
        }
        fn $has(&mut self, _: BlockPos) -> bool {
            self.$field > 0
        }
    };
}

impl AnchorIo for StockIo {
    fn take_segment(&mut self, _: BlockPos) -> bool {
        pop(&mut self.segments)
    }
    stock_fn!(take_climber, has_climber, climbers);
    stock_fn!(take_station, has_station, stations);
    stock_fn!(take_core, has_core, core);
    fn take_pod(&mut self, _: BlockPos, w: &dyn Fn(Pod) -> bool) -> Option<Pod> {
        Some(self.pods.remove(self.pods.iter().position(|p| w(*p))?))
    }
    fn deliver(&mut self, pod: Pod) -> bool {
        self.delivered.push(pod);
        true
    }
    fn unload(&mut self, _: BlockPos, p: Pod, b: Down) -> bool {
        self.unloaded.push((p, b));
        true
    }
}

#[test]
fn manifest_and_constants_are_stable() {
    assert_eq!(MANIFEST.id, "tether");
    assert_eq!(MANIFEST.version, SemVer::new(0, 2, 0));
    assert_eq!(MANIFEST.engine_min, SemVer::new(0, 2, 0));
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(
        (MANIFEST.namespaces, MANIFEST.domains),
        (&["tether"][..], &["workshop_tether"][..])
    );
    assert_eq!((DOCK_SECTIONS, MAX_STATIONS), (4, 2));
    assert_eq!(MAX_CLIMBERS, usize::from(MAX_STATIONS) + 1);
    assert_eq!((DESIGN_KG, POD_KG), (40_000, 10_000));
    assert_eq!((LOWER_MS, ANCHOR_POWER), (60_000, 200));
}

#[test]
fn site_recognizes_anchor_types_and_chunk_events_at_high_coords() {
    let mut f = Fixture::new();
    let plain = BlockPos::new(HI_X, 20, HI_Z);
    let peak = BlockPos::new(HI_X + 64, 110, HI_Z);
    let sea = BlockPos::new(HI_X - 64, 120, HI_Z + 64);
    f.place(plain, f.anchor);
    f.place(peak, f.anchor);
    f.place(BlockPos::new(sea.x + 3, sea.y - 1, sea.z - 3), f.water);
    f.place(sea, f.anchor);
    assert_eq!(f.site.view(plain).unwrap().anchor, Anchor::Plain);
    assert_eq!(f.site.view(peak).unwrap().anchor, Anchor::Mountain);
    assert_eq!(f.site.view(sea).unwrap().anchor, Anchor::Sea);

    let cpos = BlockPos::new(-HI_X, 0, -HI_Z).chunk();
    let mut chunk = Chunk::filled(BlockId(0));
    chunk.set(LocalPos::new(2, 3, 4), f.anchor);
    f.world.insert_chunk(cpos, chunk);
    let loaded = cpos.origin().offset([2, 3, 4]);
    let events = f.world.drain_events();
    assert!(f.site.apply(&f.world, &events).is_empty());
    assert_eq!(f.site.view(loaded).unwrap().anchor, Anchor::Plain);
    assert!(f
        .site
        .apply(&f.world, &[WorldEvent::ChunkUnloaded(cpos)])
        .is_empty());
    assert!(f.site.view(loaded).is_some());

    let mut empty = TetherSite::new(&Registry::new(), "anchor");
    assert!(empty.apply(&f.world, &events).is_empty());
    assert_eq!(empty.views().count(), 0);
}

#[test]
fn lowering_progress_stalls_power_and_scrap_accounting() {
    let mut f = Fixture::new();
    let pos = BlockPos::new(HI_X, 10, HI_Z);
    f.place(pos, f.anchor);
    let mut io = StockIo::default();
    assert_eq!(f.site.view(pos).unwrap().stall, Some(Stall::NoSegment));
    assert_eq!(f.site.demands(), vec![(pos, ANCHOR_POWER)]);

    f.site.set_power(pos, false);
    io.segments = 1;
    f.site.advance(LOWER_MS, &mut io);
    assert_eq!(
        (f.site.view(pos).unwrap().stall, io.segments),
        (Some(Stall::Power), 1)
    );

    f.site.set_power(pos, true);
    f.site.advance(LOWER_MS / 2, &mut io);
    let v = f.site.view(pos).unwrap();
    assert_eq!(
        (v.lowered, v.progress_ms, v.stall, io.segments),
        (0, LOWER_MS / 2, None, 0)
    );

    f.world.set_block(pos, f.stone);
    let events = f.world.drain_events();
    let scrapped = f.site.apply(&f.world, &events);
    assert_eq!(scrapped.len(), 1);
    assert_eq!((scrapped[0].pos, scrapped[0].segments), (pos, 1));
    assert!(f.site.view(pos).is_none());
}

#[test]
fn step_determinism_for_lowering_and_hauling() {
    let pos = BlockPos::new(HI_X, 16, HI_Z);
    let segs = Anchor::Plain.segments();
    let lower_ms = u64::from(segs) * LOWER_MS;
    let haul_ms = 16_000_000;
    let run = |step: u64| {
        let mut f = Fixture::new();
        f.place(pos, f.anchor);
        let mut io = StockIo {
            segments: segs,
            climbers: 2,
            stations: 1,
            core: 1,
            pods: vec![Pod::Water, Pod::Crystal, Pod::Power, Pod::Fiber],
            ..StockIo::default()
        };
        for span in [lower_ms, haul_ms] {
            let mut rem = span;
            while rem > 0 {
                let dt = rem.min(step);
                f.site.advance(dt, &mut io);
                rem -= dt;
            }
        }
        (
            f.site.view(pos).unwrap(),
            f.site.demands(),
            f.site.save(),
            io,
        )
    };
    let (v1, d1, s1, io1) = run(haul_ms);
    let (v2, d2, s2, io2) = run(7_333);
    assert_eq!((v1, d1, s1), (v2, d2, s2));
    assert_eq!(
        (io1.delivered.len(), io1.unloaded, io1.pods),
        (4, io2.unloaded, io2.pods)
    );
    assert_eq!(io1.delivered, io2.delivered);
}

#[test]
fn save_roundtrip_preserves_high_coords_and_rejects_corruption() {
    let mut f = Fixture::new();
    let p_a = BlockPos::new(HI_X, 12, HI_Z);
    let p_b = BlockPos::new(-HI_X, 130, -HI_Z);
    f.place(p_a, f.anchor);
    f.place(p_b, f.anchor);
    let seg = |segments| StockIo {
        segments,
        ..StockIo::default()
    };
    f.site.advance(LOWER_MS + 12_345, &mut seg(2));
    let bytes = f.site.save();

    let mut restored = TetherSite::new(&Registry::new(), "anchor");
    restored.load(&bytes).unwrap();
    assert_eq!(restored.save(), bytes);
    assert_eq!(restored.view(p_a), f.site.view(p_a));
    assert_eq!(restored.view(p_b), f.site.view(p_b));
    f.site.advance(LOWER_MS, &mut seg(1));
    restored.advance(LOWER_MS, &mut seg(1));
    assert_eq!(restored.view(p_a), f.site.view(p_a));
    assert_eq!(restored.view(p_b), f.site.view(p_b));

    let before = restored.view(p_a);
    let patches: &[(usize, &[u8])] = &[
        (0, &[99]),
        (29, &[3]),
        (30, &(Anchor::Plain.segments() + 1).to_le_bytes()),
        (34, &LOWER_MS.to_le_bytes()),
        (42, &[2]),
        (43, &[MAX_STATIONS + 1]),
        (45, &[DOCK_SECTIONS + 1]),
    ];
    for &(off, val) in patches {
        let mut bad = bytes.clone();
        bad[off..off + val.len()].copy_from_slice(val);
        assert!(restored.load(&bad).is_err());
        assert_eq!(restored.view(p_a), before);
    }
    let mut trailing = bytes.clone();
    trailing.push(0);
    for bad in [[].as_slice(), &bytes[..bytes.len() - 1], &trailing] {
        assert!(restored.load(bad).is_err());
        assert_eq!(restored.view(p_a), before);
    }
}

#[test]
fn dock_core_and_scrap_account_for_in_flight_pods_and_goods() {
    let mut f = Fixture::new();
    let pos = BlockPos::new(HI_X, 20, HI_Z);
    f.place(pos, f.anchor);
    let segs = Anchor::Plain.segments();
    let mut io = StockIo {
        segments: segs,
        climbers: 1,
        core: 1,
        pods: vec![Pod::Dock; 5],
        ..StockIo::default()
    };
    f.site.advance(u64::from(segs) * LOWER_MS, &mut io);
    let v0 = f.site.view(pos).unwrap();
    assert_eq!((v0.capacity_kg, v0.stall), (60_000, Some(Stall::NoClimber)));

    f.site
        .advance(v0.one_way_ms * 2 * u64::from(DOCK_SECTIONS), &mut io);
    let v1 = f.site.view(pos).unwrap();
    assert_eq!((v1.dock, v1.core, io.pods.len()), (DOCK_SECTIONS, true, 1));

    io.pods = vec![Pod::Assembly];
    f.site.advance(v0.one_way_ms + 1, &mut io);
    assert_eq!(io.delivered, vec![Pod::Assembly]);
    f.world.set_block(pos, f.stone);
    let events = f.world.drain_events();
    let scrapped = f.site.apply(&f.world, &events);
    let s = &scrapped[0];
    assert_eq!((s.segments, s.climbers, s.core), (segs, 1, true));
    assert_eq!(
        (s.dock, s.pods, s.goods[0]),
        (DOCK_SECTIONS, [None; MAX_CLIMBERS], Some(Pod::Assembly))
    );
}
