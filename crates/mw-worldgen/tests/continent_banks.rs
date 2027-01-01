//! 核对同一份山海快照选择水系版本后，旧世界不会悄悄换算法。
use mw_world::Registry;
use mw_worldgen::{landscape, Palette, WorldGen};

fn world(seed: i64, version: u8) -> WorldGen {
    let mut def = landscape::builtin();
    def.hydrology_version = version;
    let palette = Palette::register(&mut Registry::new()).unwrap();
    WorldGen::mountains(seed, palette, &def).unwrap()
}

#[test]
fn old_snapshot_round_trip_and_unknown_water_model() {
    let mut d = landscape::builtin();
    assert_eq!(d.hydrology_version, 1);
    let today = d.digest();
    d.hydrology_version = 0;
    let bytes = d.encode();
    assert!(!std::str::from_utf8(&bytes)
        .unwrap()
        .contains("hydrology_version"));
    assert_ne!(d.digest(), today);
    assert_eq!(
        landscape::Definition::decode(&bytes).unwrap().encode(),
        bytes
    );
    d.hydrology_version = 2;
    assert!(landscape::Definition::decode(&d.encode())
        .unwrap_err()
        .contains("hydrology_version"));
}

#[test]
fn a_stream_never_fills_in_the_valley_to_hold_its_water() {
    let before = world(42, 0);
    let after = world(42, 1);
    let old = before.height.mountains().unwrap().atlas();
    let map = after.height.mountains().unwrap().atlas();
    let mut repaired = 0;
    let mut streams = 0;
    for z in (-3450..-3330).step_by(2) {
        for x in (-4740..-4610).step_by(2) {
            let c = map.column(x, z);
            let sample = map.probe(x, z);
            assert!(c.bed <= sample.raw_bed);
            if let Some(surface) = c.water {
                assert!(surface > c.bed && surface >= after.height.mountains().unwrap().sea);
            }
            streams += usize::from(c.river);
            if c.river
                && old.column(x, z).river
                && old.column(x, z).bed > old.probe(x, z).raw_bed
                && c.bed < old.column(x, z).bed
            {
                repaired += 1;
            }
        }
    }
    assert!(streams > 0 && repaired > 0);
}

#[test]
fn a_diagonal_channel_is_walkable_by_faces() {
    let w = world(-12345, 1);
    let map = w.height.mountains().unwrap().atlas();
    let (x, z) = (-6240, 848);
    assert!(map.column(x, z).river);
    assert!([(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .any(|(dx, dz)| map.column(x + dx, z + dz).river));
}

#[test]
fn the_dry_triangle_across_a_lake_rim_does_not_grow_a_hole() {
    let mut def = landscape::builtin();
    def.coast_warp = 0;
    for recipe in &mut def.recipes {
        recipe.size = 1024;
    }
    let palette = Palette::register(&mut Registry::new()).unwrap();
    let w = WorldGen::mountains(-12345, palette, &def).unwrap();
    let map = w.height.mountains().unwrap().atlas();
    let wet = map.column(440, 71);
    assert!(wet.lake);
    let dry = map.column(441, 71);
    assert!(dry.water.is_none() && dry.floodway);
    assert!(dry.bed >= wet.water.unwrap());
}
