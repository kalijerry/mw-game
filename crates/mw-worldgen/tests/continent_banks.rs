//! 核对同一份山海快照选择水系版本后，旧世界不会悄悄换算法。
use mw_world::Registry;
use mw_worldgen::{landscape, Palette, WorldGen};

fn world(version: u8) -> WorldGen {
    let mut def = landscape::builtin();
    def.hydrology_version = version;
    let palette = Palette::register(&mut Registry::new()).unwrap();
    WorldGen::mountains(42, palette, &def).unwrap()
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
    let before = world(0);
    let after = world(1);
    let old = before.height.mountains().unwrap().atlas();
    let map = after.height.mountains().unwrap().atlas();
    let mut repaired = 0;
    let mut streams = 0;
    for z in (200..500).step_by(2) {
        for x in (1200..1550).step_by(2) {
            let c = map.column(x, z);
            let sample = map.probe(x, z);
            assert!(c.bed <= sample.raw_bed);
            if let Some(surface) = c.water {
                assert!(surface > c.bed && surface >= after.height.mountains().unwrap().sea);
            }
            streams += usize::from(c.river);
            if old.column(x, z).bed > old.probe(x, z).raw_bed && c.bed < old.column(x, z).bed {
                repaired += 1;
            }
        }
    }
    assert!(streams > 0 && repaired > 0);
}
