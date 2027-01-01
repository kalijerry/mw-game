//! 村庄必须在最终生成的区块上能住人，包括跨区块的门廊和坡下地基。
use mw_hamlet::{dress, residents, site_in_cell, sites_in, Site, BLOCKS, RADIUS};
use mw_world::{Aabb, BlockDef, BlockPos, BlockRegistry, Coord, Registry, AIR};
use mw_worldgen::landscape::{self, SurfaceMode};
use mw_worldgen::{Palette, WorldGen};
use std::collections::HashMap;

fn world(mode: SurfaceMode, settlements: bool) -> (WorldGen, Registry) {
    let mut def = landscape::builtin();
    def.surface_mode = mode;
    def.settlements = settlements;
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg).unwrap();
    for name in BLOCKS.into_iter().skip(1) {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    let p = p.with_loose_layers(&mut reg).unwrap();
    let wg = WorldGen::mountains(42, p, &def).unwrap();
    (dress(wg, &def.id, |n| reg.lookup(n)), reg)
}

fn hillside(wg: &WorldGen) -> Site {
    for radius in 0..=12 {
        for x in -radius..=radius {
            for (cx, cz) in [(x, radius), (radius, -x), (-x, -radius), (-radius, x)] {
                if let Some(s) = site_in_cell(wg.seed, &*wg.height, cx, cz) {
                    if (-RADIUS..=RADIUS).any(|dx| wg.height.surface(wg.seed, s.x + dx, s.z) < s.y)
                    {
                        return s;
                    }
                }
            }
        }
    }
    panic!("应能找到有挖填高差的可建村坡地");
}

#[test]
fn terraces_bridge_the_slope_and_resident_doorways_stay_dry() {
    let (wg, reg) = world(SurfaceMode::Smooth, true);
    let s = hillside(&wg);
    assert_eq!(wg.stage_names().last(), Some(&"hamlets"));
    assert_eq!(sites_in(wg.seed, &*wg.height, [s.x, s.z], [s.x, s.z]), [s]);
    let mut chunks = HashMap::new();
    let mut at = |x, y, z| {
        let pos = BlockPos::new(x, y, z);
        chunks
            .entry(pos.chunk())
            .or_insert_with(|| wg.chunk(pos.chunk()))
            .get(pos.local())
    };
    let full = |id| reg.collision_boxes(id) == [Aabb::FULL];
    for x in s.x - RADIUS..=s.x + RADIUS {
        for z in s.z - RADIUS..=s.z + RADIUS {
            let c = wg.height.mountains().unwrap().atlas().column(x, z);
            assert!(c.water.is_none() && !c.floodway);
            for y in c.bed.min(s.y) - 3..s.y {
                assert!(full(at(x, y, z)), "地基空洞 {x} {y} {z}");
            }
            if (x, z) != (s.x, s.z) {
                assert!(full(at(x, s.y, z)));
            }
            for y in s.y..=s.y + 8 {
                let id = at(x, y, z);
                assert!(!reg.def(id).unwrap().name.starts_with("base:loose_"));
            }
        }
    }
    assert_eq!(at(s.x, s.y, s.z), wg.palette.water);
    for [x, y, z] in residents(&s) {
        // 南北朝向的门、门廊和前方通道都能走入。
        for dz in -1..=1 {
            assert!(full(at(x, y - 1, z + dz)));
            assert_eq!(at(x, y, z + dz), AIR);
            assert_eq!(at(x, y + 1, z + dz), AIR);
        }
    }
}

#[test]
fn banks_floodways_and_river_beds_are_rejected_even_outside_the_wall() {
    let (wg, _) = world(SurfaceMode::Classic, true);
    let map = wg.height.mountains().unwrap();
    for (x, z) in [(1389, 327), (-5689, -281)] {
        let wet = map.atlas().column(x, z);
        assert!(wet.river || wet.lake);
        assert!(map.foundation(x, z, RADIUS).is_none());
        assert!(map.foundation(x + RADIUS + 3, z, RADIUS).is_none());
    }
    let dry_gully = (1300..=1480).find_map(|x| {
        (240..=420).find_map(|z| {
            let c = map.atlas().column(x, z);
            (c.floodway && c.water.is_none() && c.bed > map.sea + 2).then_some((x, z))
        })
    });
    let (x, z) = dry_gully.expect("河谷中应有暂时露出的过水带");
    assert!(map.foundation(x, z, 0).is_none());
    assert!(map.foundation(Coord::MAX, Coord::MIN, RADIUS).is_none());
}

#[test]
fn old_snapshots_and_basic_landscapes_do_not_acquire_hamlets() {
    let (classic, _) = world(SurfaceMode::Classic, true);
    let s = hillside(&classic);
    for (mode, enabled) in [(SurfaceMode::Classic, false), (SurfaceMode::Basic, true)] {
        let (wg, _) = world(mode, enabled);
        assert!(!wg.stage_names().contains(&"hamlets"));
        assert!(site_in_cell(wg.seed, &*wg.height, s.cell[0], s.cell[1]).is_none());
    }
}
