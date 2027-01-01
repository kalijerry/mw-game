//! 独立地形定义在真实区块、出生搜索和远景查询之间的交接。

use mw_world::{BlockId, BlockPos, Coord, Registry, AIR};
use mw_worldgen::envelope::{column_bed, column_envelope};
use mw_worldgen::{find_preset_spawn, landscape, Palette, WorldGen};

fn world(seed: i64) -> WorldGen {
    let p = Palette::register(&mut Registry::new()).unwrap();
    let mut def = landscape::builtin();
    // 冻结无扭曲的旧档样点。内置新布局另行检查。
    def.coast_warp = 0;
    WorldGen::mountains(seed, p, &def).unwrap()
}

fn block(wg: &WorldGen, x: Coord, y: Coord, z: Coord) -> BlockId {
    let pos = BlockPos::new(x, y, z);
    wg.chunk(pos.chunk()).get(pos.local())
}

fn compare(wg: &WorldGen, x: Coord, z: Coord) {
    let ctx = wg.ctx();
    let (level, cover) = column_envelope(&ctx, x, z).far_top();
    let (bed, ground) = column_bed(&ctx, x, z);
    assert_eq!(bed, wg.height.surface(wg.seed, x, z));
    assert_eq!(block(wg, x, level, z), cover, "顶面 {x} {level} {z}");
    assert_eq!(block(wg, x, bed, z), ground, "基底 {x} {bed} {z}");
    assert_eq!(block(wg, x, level + 1, z), AIR, "净空 {x} {level} {z}");
    if level > bed + 1 {
        assert_eq!(block(wg, x, level - 1, z), wg.palette.water);
    }
}

#[test]
fn bent_coasts_keep_peaks_rivers_and_legacy_snapshot_bytes() {
    let mut def = landscape::builtin();
    let wg =
        WorldGen::mountains(42, Palette::register(&mut Registry::new()).unwrap(), &def).unwrap();
    let map = wg.height.mountains().unwrap();
    let legacy = world(42);
    let old = legacy.height.mountains().unwrap();
    // 三次平移依次逆推的雪峰、河谷、高湖和出生低地。
    for ((a, b), (x, z)) in [
        ((1260, 274), (1188, 966)),
        ((-6794, 458), (-7039, -609)),
        ((1168, -508), (1389, 327)),
        ((-5184, 1102), (-5689, -281)),
        ((0, 0), (0, 0)),
    ] {
        assert_eq!(map.sample(x, z), old.sample(a, b));
        assert_eq!(map.atlas().overview(x, z), old.atlas().overview(a, b));
        if x != 0 {
            compare(&wg, x, z);
        }
    }
    let spawn = find_preset_spawn(&wg).unwrap();
    assert_eq!((spawn.x, spawn.y, spawn.z), (0, 78, 0));
    assert_eq!(map.sample(39, 43).cover, wg.palette.water);
    let changed = def.digest();
    def.coast_warp = 0;
    let previous = def.encode();
    assert!(!std::str::from_utf8(&previous)
        .unwrap()
        .contains("coast_warp"));
    let restored = landscape::Definition::decode(&previous).unwrap();
    assert_eq!(restored.encode(), previous);
    assert_ne!(restored.digest(), changed);
    def.coast_warp = 101;
    assert!(landscape::Definition::decode(&def.encode()).is_err());
}

#[test]
fn actual_peaks_river_and_frozen_lake_match_envelope() {
    let wg = world(42);
    let map = wg.height.mountains().unwrap();
    for (x, z) in [(1260, 274), (-6794, 458)] {
        let c = map.sample(x, z);
        assert!(c.bed > map.sea + 500);
        assert_eq!(c.top, wg.palette.snow);
        compare(&wg, x, z);
    }
    let ice = map.sample(-5184, 1102);
    assert!(ice.level > map.sea + 300 && ice.level > ice.bed);
    assert_eq!(ice.cover, wg.palette.decor.ice);
    for x in [-5185, -5184] {
        compare(&wg, x, 1102);
    }
    let river = map.sample(1168, -508);
    assert!(river.level > map.sea && river.level > river.bed);
    assert_eq!(river.cover, wg.palette.water);
    compare(&wg, 1168, -508);
    let (x, z) = (-9200..-2400)
        .step_by(32)
        .find_map(|x| {
            (-3550..3550).step_by(32).find_map(|z| {
                let c = map.atlas().column(x, z);
                (c.river && c.water.is_some_and(|y| y <= map.sea + 3)).then_some((x, z))
            })
        })
        .expect("低地入海口");
    compare(&wg, x, z);
}

#[test]
fn a_gentle_dry_spawn_and_reachable_ore_seams() {
    for seed in [42, 0, -12345] {
        let wg = world(seed);
        let spawn = find_preset_spawn(&wg).unwrap();
        let (x, y, z) = (spawn.x, spawn.y, spawn.z);
        assert_ne!(block(&wg, x, y - 1, z), AIR);
        assert_eq!(block(&wg, x, y, z), AIR);
        assert_eq!(block(&wg, x, y + 1, z), AIR);
        let map = wg.height.mountains().unwrap();
        for dx in -1..=1 {
            for dz in -1..=1 {
                let c = map.sample(x + dx, z + dz);
                assert!(c.level == c.bed && c.bed.abs_diff(y - 1) <= 2);
            }
        }
        let deposits =
            wg.deposits
                .anchors_in(seed, &*wg.height, x - 256, z - 256, x + 256, z + 256);
        assert!(deposits.iter().any(|d| {
            let kind = &wg.deposits.kinds()[d.kind];
            d.y < map.sample(d.x, d.z).bed && block(&wg, d.x, d.y, d.z) == kind.root
        }));
    }
}

#[test]
fn lake_beds_do_not_grow_ore_outcrops() {
    use mw_worldgen::ores::Deposit;
    let wg = world(42);
    let d = Deposit {
        x: -5184,
        y: 28,
        z: 1102,
        kind: 0,
    };
    for (x, z) in d.outcrop_columns(wg.seed, &*wg.height) {
        let c = wg.height.land_column(x, z).unwrap();
        assert_eq!(c.level, c.bed);
    }
}

#[test]
fn a_pack_can_move_the_snow_line_change_soil_and_disable_plants() {
    let mut def = landscape::builtin();
    def.coast_warp = 0;
    for r in &mut def.recipes {
        r.snow_line = 1600;
        r.surface = "base:gravel".into();
        r.vegetation = 0;
    }
    let p = Palette::register(&mut Registry::new()).unwrap();
    let wg = WorldGen::mountains(42, p, &def).unwrap();
    let map = wg.height.mountains().unwrap();
    let c = map.sample(0, 0);
    assert_eq!(c.top, wg.palette.gravel);
    assert_eq!(c.vegetation, 0);
    assert_ne!(map.sample(1260, 274).top, wg.palette.snow);
    compare(&wg, 0, 0);
}
