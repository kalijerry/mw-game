//! 载具液压扩展的实际移交、冻结重存、跨物理步恢复以及畸形存档。
mod common;

use common::{fleet, Yard, CAR};
use mw_fleet::{
    decode_note, BallastControl, Catalog, Heading, SpaceKey, VehicleNote, BALLAST, CORE, HATCH,
    PUMP,
};
use mw_save::Writer;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Coord};

const TAG: &[u8] = b"mw:hydraulics\0";

fn craft() -> (Yard, SpaceKey) {
    let mut y = Yard::new();
    for name in [BALLAST, HATCH, PUMP] {
        y.registry.register(BlockDef::solid(name, 0)).unwrap();
    }
    let grass = y.id("base:grass");
    y.catalog = Catalog::read(&y.registry, y.registry.len(), |b| b == grass);
    // 格子以顶部核心为原点。两侧各有一个活动舱口，船头朝东。
    let core = BlockPos::new(8, 9, 8);
    for x in -1..=1 {
        for z in -1..=1 {
            for h in -2..=0 {
                let part = match (x, h, z) {
                    (0, 0, 0) => CORE,
                    (0, -2, 0) => PUMP,
                    (0, -1, 0) => continue,
                    (-1 | 1, -1, 0) => HATCH,
                    (_, -2, 1) => BALLAST,
                    _ => "base:planks",
                };
                y.set(core.offset([x, h, z]), y.id(part));
            }
        }
    }
    let key = y.launch(core, Heading::East).unwrap();
    let water = y.id("base:water");
    for x in 3..=13 {
        for z in 3..=13 {
            for h in 4..=10 {
                y.set(BlockPos::new(x, h, z), water);
            }
        }
    }
    assert!(y.fleet.set_ballast(key, BallastControl::Flow(1.0)));
    assert!(y.fleet.supply_pumps(key, 1000.0));
    for x in [1, -1] {
        let p = BlockPos::new(x, -1, 0);
        assert!(y.fleet.set_hatch(key, p, true));
        assert!(y.fleet.is_hatch_open(key, p));
    }
    assert!(!y
        .fleet
        .set_hatch(key, BlockPos::new(Coord::MAX, -1, 0), false));
    y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
    y.ms += 9;
    y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
    (y, key)
}

fn saved(y: &mut Yard, key: SpaceKey) -> (Vec<u8>, VehicleNote) {
    y.fleet.write_notes(&mut y.spaces);
    let bytes = y.spaces.get(key).unwrap().note().to_vec();
    let note = decode_note(&bytes).unwrap().unwrap();
    (bytes, note)
}

fn replace_ext(bytes: &[u8], ext: &[u8]) -> Vec<u8> {
    let old = decode_note(bytes).unwrap().unwrap().extensions;
    let mut v = bytes[..bytes.len() - 4 - old.len()].to_vec();
    v.extend_from_slice(&(ext.len() as u32).to_le_bytes());
    v.extend_from_slice(ext);
    v
}

#[test]
fn first_step_after_frozen_resave_pumps_once_and_keeps_both_hatches() {
    let (mut y, key) = craft();
    let (bytes, note) = saved(&mut y, key);
    let h = note.memory.hydraulics.unwrap();
    assert_eq!(h.open_hatches().len(), 2);
    assert_eq!(h.control(), BallastControl::Flow(1.0));
    assert_eq!(h.available(), 1000.0);
    assert_eq!(h.status(), y.fleet.ballast_status(key).unwrap());
    // 一台泵每秒 1.5 格³，120 Hz。第一次存档故意不在整毫秒的步边界上。
    assert!((h.status().volume - 0.0125).abs() < 1e-6);
    assert!(h.displacement() > 0.0);
    assert!(note.memory.flood.iter().any(|&f| f > 0.0));
    let pos = bytes.windows(TAG.len()).position(|w| w == TAG).unwrap();
    eprintln!("两个活动舱口、供电中，液压块共 {} 字节", bytes.len() - pos);
    assert!(bytes.len() - pos <= 85);
    let mut back = fleet();
    assert!(back.restore(&y.spaces, &y.catalog).is_empty());
    assert_eq!(back.steps(), y.fleet.steps());
    assert!(!back.set_ballast(key, BallastControl::Off));
    for _ in 0..5 {
        back.write_notes(&mut y.spaces);
        assert_eq!(y.spaces.get(key).unwrap().note(), bytes);
    }
    y.ms += 8;
    back.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
    let st = back.ballast_status(key).unwrap();
    assert!((st.volume - 0.025).abs() < 1e-6, "{st:?}");
    assert!(st.used_power > 0.0);
    for x in [1, -1] {
        assert!(back.is_hatch_open(key, BlockPos::new(x, -1, 0)));
    }
    y.fleet = back;
    for ctl in [
        BallastControl::Depth(0.0),
        BallastControl::Pilot,
        BallastControl::Off,
    ] {
        assert!(y.fleet.set_ballast(key, ctl));
        let (_, n) = saved(&mut y, key);
        assert_eq!(n.memory.hydraulics.unwrap().control(), ctl);
    }
}

#[test]
fn old_notes_do_not_grow_and_length_delimited_custom_data_is_opaque() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    let (bytes, n) = saved(&mut y, key);
    assert!(n.memory.hydraulics.is_none());
    assert!(!bytes.windows(TAG.len()).any(|w| w == TAG));
    let mut other = Writer::new();
    other.bytes(b"mw:hydraulics\0mw:state\0mw:armor\0mw:hydro\0");
    let prefix = [
        b"custom:extmw:vendor.future-v2\0".as_slice(),
        &other.finish(),
    ]
    .concat();
    let mut ext = prefix.clone();
    ext.extend(n.extensions);
    y.spaces
        .get_mut(key)
        .unwrap()
        .set_note(replace_ext(&bytes, &ext));
    for _ in 0..3 {
        let (_, n) = saved(&mut y, key);
        assert!(n.memory.hydraulics.is_none());
        assert!(n.extensions.starts_with(&prefix));
        assert_eq!(n.extensions.len(), ext.len());
        assert!(n.hydro().unwrap().is_some());
    }
}

#[test]
fn rejects_invalid_blocks_before_allocating_or_claiming_a_space() {
    let (mut y, key) = craft();
    let (bytes, note) = saved(&mut y, key);
    let start = note
        .extensions
        .windows(TAG.len())
        .position(|w| w == TAG)
        .unwrap();
    let block = &note.extensions[start..];
    let reject = |ext: &[u8]| assert!(decode_note(&replace_ext(&bytes, ext)).is_err());
    for end in TAG.len()..block.len() {
        reject(&block[..end]);
    }
    reject(&[block, block].concat());
    let header = TAG.len() + 4;
    for (index, bad) in [
        (TAG.len(), u32::MAX.to_le_bytes().to_vec()),
        (header, vec![255]),
        (header + 2, vec![0xff]),
        (header + 3, f32::NAN.to_le_bytes().to_vec()),
        (header + 3, 2.0f32.to_le_bytes().to_vec()),
        (block.len() - 12, u32::MAX.to_le_bytes().to_vec()),
        (block.len() - 4, u32::MAX.to_le_bytes().to_vec()),
        (
            block.len() - 4,
            block[block.len() - 8..block.len() - 4].to_vec(),
        ),
    ] {
        let mut corrupted = block.to_vec();
        corrupted[index..index + bad.len()].copy_from_slice(&bad);
        reject(&corrupted);
    }
    let bad = replace_ext(&bytes, &block[..header]);
    y.spaces.get_mut(key).unwrap().set_note(bad.clone());
    let mut back = fleet();
    assert_eq!(back.restore(&y.spaces, &y.catalog), [key]);
    back.write_notes(&mut y.spaces);
    assert_eq!(y.spaces.get(key).unwrap().note(), bad);
}

#[test]
fn first_transfer_writes_only_the_new_vehicle_until_a_full_save() {
    let (mut y, key) = craft();
    let p = BlockPos::new(CAR.x + 15, CAR.y, CAR.z);
    let core = y.car(p);
    let other = y.launch(core, Heading::North).unwrap();
    let clean = y.spaces.get(other).unwrap().note().to_vec();
    y.fleet.write_note(&mut y.spaces, key);
    let once = y.spaces.get(key).unwrap().note().to_vec();
    assert!(decode_note(&once)
        .unwrap()
        .unwrap()
        .memory
        .hydraulics
        .is_some());
    assert_eq!(y.spaces.get(other).unwrap().note(), clean);

    assert!(y.fleet.supply_pumps(key, 0.0));
    y.fleet.write_note(&mut y.spaces, other);
    assert_eq!(y.spaces.get(key).unwrap().note(), once);
    let (full, new) = saved(&mut y, key);
    assert_ne!(full, once);
    assert_eq!(new.memory.hydraulics.unwrap().available(), 0.0);
    assert!(decode_note(y.spaces.get(other).unwrap().note())
        .unwrap()
        .unwrap()
        .memory
        .hydraulics
        .is_none());
}
