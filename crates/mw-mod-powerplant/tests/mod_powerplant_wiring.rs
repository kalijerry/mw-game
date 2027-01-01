//! `mw-mod-powerplant` 集成测试：清单、设备目录、端口分类、设备生命周期与存档校验。

use std::collections::{BTreeMap, BTreeSet};

use mw_machine::{Factory, Plant};
use mw_mod_powerplant::{
    port_rating, Ids, Kind, PortBlocks, Ports, PowerPlantSite, Role, Run, Supply, BEAT_MS,
    BUFFER_SECONDS, CONSOLE_BLOCK, FLUID_KEYS, ITEM_KEYS, KINDS, MANIFEST, PLUME_BLOCK,
    SCREEN_BLOCK, STATION_RADIUS,
};
use mw_power::{rated_power, GreedyAllocator, Grid, GridSpec, SourceKind};
use mw_runtime::{SemVer, Writer};
use mw_structure::power_plants as bp;
use mw_world::{BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Coord, WorldEvent, AIR};

struct TestBlocks {
    defs: BTreeMap<BlockId, BlockDef>,
    by_name: BTreeMap<String, BlockId>,
}

impl TestBlocks {
    fn new() -> Self {
        let mut reg = Self {
            defs: BTreeMap::new(),
            by_name: BTreeMap::new(),
        };
        let fixed = [
            CONSOLE_BLOCK,
            SCREEN_BLOCK,
            PLUME_BLOCK,
            bp::ITEM_IN_BLOCK,
            bp::ITEM_OUT_BLOCK,
            bp::INLET_BLOCK,
            bp::OUTLET_BLOCK,
            bp::VALVE_BLOCK,
            bp::COOLANT_BLOCK,
            bp::BOOSTER_BLOCK,
            bp::WASTE_BLOCK,
            bp::FUEL_PORT_BLOCK,
            bp::PLASMA_PORT_BLOCK,
            bp::STEAM_PORT_BLOCK,
        ];
        for name in fixed {
            reg.add(name);
        }
        reg.add(&format!("{SCREEN_BLOCK}{}", mw_world::glow::READY_SUFFIX));
        reg.add(&format!("{SCREEN_BLOCK}{}", mw_world::glow::LIT_SUFFIX));
        for tier in 1..=7u8 {
            reg.add(&format!("{}_t{tier}", bp::ENERGY_PORT_PREFIX));
        }
        for name in bp::tiers(bp::FLUID_IN_PREFIX)
            .into_iter()
            .chain(bp::tiers(bp::FLUID_OUT_PREFIX))
        {
            reg.add(&name);
        }
        for part in bp::PLANT_PARTS {
            reg.add(part.block());
        }
        for (name, _) in KINDS.iter().flat_map(|k| k.controllers()) {
            reg.add(&name);
        }
        reg
    }

    fn add(&mut self, name: &str) {
        if self.by_name.contains_key(name) {
            return;
        }
        let id = BlockId(self.defs.len() as u32 + 1);
        self.defs.insert(id, BlockDef::solid(name, 1));
        self.by_name.insert(name.to_owned(), id);
    }
}

impl BlockRegistry for TestBlocks {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        self.defs.get(&id)
    }
    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.by_name.get(name).copied()
    }
    fn len(&self) -> usize {
        self.defs.len() + 1
    }
}

struct EmptyWorld;

impl BlockAccess for EmptyWorld {
    fn block(&self, _pos: BlockPos) -> Option<BlockId> {
        Some(AIR)
    }
}

fn new_factory() -> Factory {
    Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ))
}

fn new_ids() -> Ids {
    Ids::resolve(
        |k| ITEM_KEYS.iter().position(|x| *x == k).map(|i| i as u32 + 1),
        |k| {
            FLUID_KEYS
                .iter()
                .position(|x| *x == k)
                .map(|i| i as u32 + 100)
        },
    )
}

fn pos(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn put_rec(w: &mut Writer, at: BlockPos, tag: u8, ms: u64, buf: &[u64], state: &[u8]) {
    w.pos(at).u8(tag).u64(ms).u8(buf.len() as u8);
    for &b in buf {
        w.u64(b);
    }
    w.bytes(state);
}

#[test]
fn manifest_and_key_tables_are_consistent() {
    assert_eq!(MANIFEST.id, "powerplant");
    assert_eq!(MANIFEST.version, SemVer::new(0, 2, 0));
    assert_eq!(MANIFEST.engine_min, SemVer::new(0, 2, 0));
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(MANIFEST.namespaces, &["powerplant"]);
    assert_eq!(MANIFEST.domains, &["workshop_powerplants"]);
    const {
        assert!(BEAT_MS > 0 && BUFFER_SECONDS > 0 && STATION_RADIUS > 0);
    }

    let items: BTreeSet<_> = ITEM_KEYS.iter().copied().collect();
    let fluids: BTreeSet<_> = FLUID_KEYS.iter().copied().collect();
    assert_eq!(items.len(), ITEM_KEYS.len());
    assert_eq!(fluids.len(), FLUID_KEYS.len());

    let ids = new_ids();
    assert_eq!(ids.item("straw"), Some(1));
    assert_eq!(ids.fluid("steam"), Some(101));
    assert_eq!(ids.item("nonexistent_item"), None);
    assert_eq!(ids.fluid("nonexistent_fluid"), None);
}

#[test]
fn kinds_catalog_tags_ratings_and_port_classification() {
    let (mut tags, mut blueprints) = (BTreeSet::new(), BTreeSet::new());
    for kind in KINDS {
        assert!(tags.insert(kind.tag()));
        assert_eq!(Kind::from_tag(kind.tag()), Some(kind));
        assert!(!kind.blueprint_id().is_empty() && blueprints.insert(kind.blueprint_id()));
        assert!(!kind.controllers().is_empty());
        assert_eq!(kind.is_load(), kind == Kind::Fusion);
        let src = if kind == Kind::DryStore {
            SourceKind::Free
        } else {
            SourceKind::Fuel
        };
        assert_eq!(kind.source_kind(), src);
    }
    assert_eq!(Kind::from_tag(KINDS.len() as u8), None);
    assert_eq!(Kind::from_tag(u8::MAX), None);

    let mut prev = 0;
    for tier in 1..=7u8 {
        let rating = port_rating(tier);
        assert_eq!(rating, rated_power(tier));
        assert!(rating >= prev);
        prev = rating;
    }

    let blocks = TestBlocks::new();
    let port_blocks = PortBlocks::new(&blocks);
    let power: BTreeSet<_> = port_blocks.power_blocks().into_iter().collect();
    let hatches: BTreeSet<_> = port_blocks.hatch_blocks().into_iter().collect();
    let controllers: BTreeSet<_> = PortBlocks::controller_blocks(&blocks).into_iter().collect();
    assert_eq!(power.len(), 7);
    assert!(!hatches.is_empty() && !controllers.is_empty());
    assert!(power.is_disjoint(&hatches));
    assert!(power.is_disjoint(&controllers));
    assert!(hatches.is_disjoint(&controllers));
    let item_in = blocks.lookup(bp::ITEM_IN_BLOCK).unwrap();
    assert_eq!(port_blocks.role(item_in), Some(Role::ItemIn));
}

#[test]
fn all_devices_round_trip_and_zero_dt_is_deterministic() {
    let (ids, ports) = (new_ids(), Ports::default());
    for kind in KINDS {
        let tiers: &[u8] = if kind == Kind::Fusion {
            &[5, 6, 7]
        } else {
            &[3]
        };
        for &tier in tiers {
            let mut dev = kind.new_device(tier);
            let before = dev.save();
            let restored = kind.restore(&before).expect("valid saved bytes");
            assert_eq!(restored.save(), before, "{kind:?} tier {tier} mismatch");
            assert!(kind.restore(&[]).is_none(), "{kind:?} accepted empty");
            let mut short = before.clone();
            short.pop();
            assert!(kind.restore(&short).is_none(), "{kind:?} accepted short");

            let out = dev.run(Run {
                dt_ms: 0,
                room_mu: 100_000,
                cap: port_rating(tier),
                grid_units: 0,
                ports: &ports,
                ids: &ids,
            });
            assert_eq!(dev.save(), before, "{kind:?} mutated on dt_ms = 0");
            if kind == Kind::DryStore {
                assert!(matches!(out, Supply::Free(0)));
            }
            assert!(!kind.ready(&ports));
        }
    }

    let mut pool = Kind::Pool.new_device(6);
    assert_eq!(pool.shelter(), Some(false));
    pool.set_shelter(true);
    assert_eq!(pool.shelter(), Some(true));
    assert!(pool.set_valve(250));
    assert_eq!(pool.valve(), None);
}

#[test]
fn site_save_load_preserves_64bit_coords_and_validates_payload() {
    let blocks = TestBlocks::new();
    let mut factory = new_factory();
    let mut site = PowerPlantSite::install(&mut factory, &blocks, new_ids());
    assert_eq!(site.count(), 0);
    assert!(site.is_console(blocks.lookup(CONSOLE_BLOCK).unwrap()));
    assert!(site.is_screen(blocks.lookup(SCREEN_BLOCK).unwrap()));
    assert!(!site.is_console(AIR));

    let far = pos((1_i64 << 33) + 7, 64, -((1_i64 << 34) + 9));
    assert_eq!(site.kind_at(far), None);
    assert_eq!(site.status(far), None);
    assert_eq!(site.fission_life(far, 0, 0), None);
    assert!(!site.set_valve(far, 100));
    assert_eq!(site.valve_range(far), None);
    assert_eq!(site.fusion_charge(far), None);
    assert_eq!(site.shelter(far), None);
    assert_eq!(site.missing_part(far), None);
    assert!(site.part_view(&EmptyWorld, far).is_none());
    assert!(site.station(far, |_| true).kinds.is_empty());
    assert!(site.screen(far, |_| true).kinds.is_empty());

    site.apply(&mut factory, &EmptyWorld, &[], |_| None);
    let ev = WorldEvent::BlockChanged {
        pos: far,
        old: AIR,
        new: AIR,
    };
    site.apply(&mut factory, &EmptyWorld, &[ev], |_| None);

    let saved_empty = site.save(&factory);
    assert!(site.load(&saved_empty).unwrap().is_empty());

    let state = Kind::Incinerator.new_device(3).save();
    let tag = Kind::Incinerator.tag();
    let mut w = Writer::new();
    w.u8(1).u32(4);
    put_rec(&mut w, far, tag, 1234, &[500, 600], &state);
    put_rec(&mut w, pos(1, 2, 3), 250, 0, &[], &[]);
    put_rec(&mut w, pos(4, 5, 6), Kind::Turbine.tag(), 0, &[], &[]);
    put_rec(&mut w, far, tag, 9999, &[1], &state);
    assert_eq!(site.load(&w.finish()).unwrap().len(), 3);

    // 版本错误、截断、尾部多余会拒绝并保持原有待接手记录（含高 64 位坐标）。
    let mut bad_ver = saved_empty.clone();
    bad_ver[0] = 99;
    assert!(site.load(&bad_ver).is_err());
    assert!(site.load(&saved_empty[..2]).is_err());
    let mut trailing = saved_empty.clone();
    trailing.push(0xAA);
    assert!(site.load(&trailing).is_err());

    let roundtrip = site.save(&factory);
    let mut reloaded = PowerPlantSite::install(&mut new_factory(), &blocks, new_ids());
    assert!(reloaded.load(&roundtrip).unwrap().is_empty());
    assert_eq!(reloaded.save(&new_factory()), roundtrip);
}
